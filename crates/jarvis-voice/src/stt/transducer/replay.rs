//! The audio given again to a fresh stream after an end of utterance:
//! the model's last chunk ends past the end it
//! found, so the start of the next sentence may sit in it. Pure
//! bookkeeping, apart from sherpa-onnx.

use std::collections::VecDeque;
use std::time::Duration;

use crate::stt::model::{REPLAY_MAX, TransducerSettings};
use crate::vad::{SAMPLE_RATE, samples_in};

/// What the utterance that just ended held: each replays its own length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Utterance {
    /// The model wrote text: [`TransducerSettings::replay_after_text`].
    WithText,
    /// Silence or noise: [`TransducerSettings::replay_without_text`].
    Empty,
}

/// The last samples received, and what the stream holds since its last
/// reset.
#[derive(Debug)]
pub(super) struct Replay {
    /// The last samples received, [`REPLAY_MAX`] at most.
    tail: VecDeque<f32>,
    /// Samples received since the last reset, replay excluded: only these
    /// may be replayed.
    since_reset: usize,
    /// Samples replayed into the stream since the last reset: the stream
    /// counts them in the utterance's length.
    replayed: usize,
}

impl Replay {
    pub(super) fn new() -> Self {
        Self {
            tail: VecDeque::with_capacity(sample_count(REPLAY_MAX)),
            since_reset: 0,
            replayed: 0,
        }
    }

    /// Keeps `piece`, just given to the stream.
    pub(super) fn push(&mut self, piece: &[f32]) {
        self.since_reset += piece.len();
        let capacity = sample_count(REPLAY_MAX);
        // Only the end of a block longer than the tail can be replayed.
        let piece = &piece[piece.len().saturating_sub(capacity)..];
        let overflow = (self.tail.len() + piece.len()).saturating_sub(capacity);
        self.tail.drain(..overflow);
        self.tail.extend(piece);
    }

    /// The stream found the end of `utterance` and was reset: returns the
    /// samples to give it again, counted as already in the new utterance.
    pub(super) fn after_end(
        &mut self,
        utterance: Utterance,
        settings: &TransducerSettings,
    ) -> &[f32] {
        let n = replay_len(
            utterance,
            self.since_reset + self.replayed,
            self.since_reset.min(self.tail.len()),
            settings,
        );
        self.since_reset = 0;
        self.replayed = n;
        let tail = self.tail.make_contiguous();
        &tail[tail.len() - n..]
    }

    /// Forgets everything, as a new stream holds nothing.
    pub(super) fn clear(&mut self) {
        self.tail.clear();
        self.since_reset = 0;
        self.replayed = 0;
    }
}

/// Samples to give again to the fresh stream after an end of utterance:
/// the replay of `settings` for `utterance`, at most the `available`
/// samples received since the last reset, and none after a cut by length
/// (rule 3, continuous speech), which would give words again. `in_stream`
/// counts what the stream held, replay included, as rule 3 does.
fn replay_len(
    utterance: Utterance,
    in_stream: usize,
    available: usize,
    settings: &TransducerSettings,
) -> usize {
    if in_stream >= sample_count(settings.max_utterance) {
        return 0;
    }
    sample_count(match utterance {
        Utterance::WithText => settings.replay_after_text,
        Utterance::Empty => settings.replay_without_text,
    })
    .min(available)
}

/// Samples in `duration` at 16 kHz.
fn sample_count(duration: Duration) -> usize {
    samples_in(duration, SAMPLE_RATE).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::{
        Duration, REPLAY_MAX, Replay, SAMPLE_RATE, TransducerSettings, Utterance, replay_len,
        sample_count,
    };

    const SECOND: usize = SAMPLE_RATE as usize;

    fn settings() -> TransducerSettings {
        TransducerSettings {
            replay_after_text: Duration::from_secs(1),
            replay_without_text: Duration::from_millis(500),
            ..TransducerSettings::NEMOTRON
        }
    }

    #[test]
    fn the_replay_is_bounded_by_what_was_received_and_skipped_after_a_cut_by_length() {
        let s = settings();
        assert_eq!(
            replay_len(Utterance::WithText, 3 * SECOND, 3 * SECOND, &s),
            SECOND
        );
        assert_eq!(
            replay_len(Utterance::Empty, 3 * SECOND, 3 * SECOND, &s),
            SECOND / 2
        );
        // A short utterance replays only what it received.
        assert_eq!(
            replay_len(Utterance::WithText, SECOND / 4, SECOND / 4, &s),
            SECOND / 4
        );
        // Rule 3 counts the replay given to the stream: 3 s replayed plus
        // 17 s received reach the 20 s limit, and nothing is replayed.
        let replay = TransducerSettings {
            replay_after_text: Duration::from_secs(3),
            ..s
        };
        assert_eq!(
            replay_len(Utterance::WithText, 20 * SECOND, 17 * SECOND, &replay),
            0
        );
        assert_eq!(
            replay_len(Utterance::WithText, 19 * SECOND, 17 * SECOND, &replay),
            3 * SECOND
        );
    }

    #[test]
    fn the_last_samples_are_replayed_once_and_never_after_a_clear() {
        let s = settings();
        let mut replay = Replay::new();
        // 48,000 distinct samples, to check their order.
        let audio: Vec<f32> = (0..3 * SECOND)
            .map(|i| f32::from(u16::try_from(i).unwrap()))
            .collect();
        for piece in audio.chunks(SECOND / 50) {
            replay.push(piece);
        }
        // The last second, in order.
        assert_eq!(
            replay.after_end(Utterance::WithText, &s),
            &audio[2 * SECOND..]
        );
        // Nothing was received since: nothing to give again.
        assert_eq!(replay.after_end(Utterance::Empty, &s), &[] as &[f32]);
        replay.push(&audio[..SECOND]);
        replay.clear();
        assert_eq!(replay.after_end(Utterance::WithText, &s), &[] as &[f32]);
    }

    #[test]
    fn the_tail_keeps_only_the_longest_replay() {
        let mut replay = Replay::new();
        // One block longer than the tail, then the usual 20 ms blocks.
        let mut six_seconds = vec![0.0; 6 * SECOND];
        six_seconds[SECOND] = 1.0;
        replay.push(&six_seconds);
        assert_eq!(replay.tail.len(), sample_count(REPLAY_MAX));
        assert_eq!(replay.tail.front(), Some(&1.0), "the last 5 s are kept");
        replay.push(&[0.5; SECOND / 50]);
        assert_eq!(replay.tail.len(), sample_count(REPLAY_MAX));
        assert_eq!(replay.tail.back(), Some(&0.5));
    }
}
