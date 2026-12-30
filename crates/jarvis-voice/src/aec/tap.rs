//! The speaker's output, copied into the echo canceller's reference.

use tokio_util::sync::CancellationToken;

use super::reference::EchoReference;
use crate::resample::Resampler;
use crate::tts::{AudioOutput, OutputError, Speech};

/// An [`AudioOutput`] that also writes what it plays into an
/// [`EchoReference`], resampled to 16 kHz: the output the
/// [`Speaker`](crate::Speaker) is given when echo cancellation runs.
///
/// Each sentence goes into the reference just before it is played, so the
/// reference never comes after its echo. A sentence cut by a stop is
/// cleared from the reference: the rest of it never sounds.
pub struct EchoTap<O> {
    output: O,
    reference: EchoReference,
    /// The resampler of the last rate played, kept across sentences.
    resampler: Option<(u32, Resampler)>,
    /// One sentence at 16 kHz, kept to reuse its memory.
    resampled: Vec<f32>,
}

impl<O: std::fmt::Debug> std::fmt::Debug for EchoTap<O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EchoTap")
            .field("output", &self.output)
            .finish_non_exhaustive()
    }
}

impl<O: AudioOutput> EchoTap<O> {
    /// Plays through `output` and copies what it plays into `reference`.
    pub fn new(output: O, reference: EchoReference) -> Self {
        Self {
            output,
            reference,
            resampler: None,
            resampled: Vec::new(),
        }
    }

    fn copy_to_reference(&mut self, speech: &Speech) {
        let resampler = match &mut self.resampler {
            Some((rate, resampler)) if *rate == speech.sample_rate => resampler,
            slot => match Resampler::new(speech.sample_rate) {
                Ok(resampler) => &mut slot.insert((speech.sample_rate, resampler)).1,
                Err(error) => {
                    // Played without a reference: the echo stays, the
                    // answer is still heard.
                    tracing::warn!(%error, "no echo reference for this sentence");
                    return;
                }
            },
        };
        // The whole sentence, its end included, so the reference holds it
        // before it sounds and nothing of it is left for the next one.
        match resampler.resample_clip(&speech.samples, &mut self.resampled) {
            Ok(()) => self.reference.push(&self.resampled),
            Err(error) => tracing::warn!(%error, "no echo reference for this sentence"),
        }
    }
}

impl<O: AudioOutput> AudioOutput for EchoTap<O> {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        if !stop.is_cancelled() {
            self.copy_to_reference(speech);
        }
        let played = self.output.play(speech, stop);
        if stop.is_cancelled() || played.is_err() {
            self.reference.clear();
        }
        played
    }

    /// A part of a sentence goes to the reference as a sentence
    /// does, just before it plays.
    fn play_part(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        if !stop.is_cancelled() {
            self.copy_to_reference(speech);
        }
        let played = self.output.play_part(speech, stop);
        if stop.is_cancelled() || played.is_err() {
            self.reference.clear();
        }
        played
    }

    /// The few milliseconds an output still holds of a sentence at its end
    /// are not copied to the reference: AEC3 does without them.
    fn end_sentence(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        self.output.end_sentence(stop)
    }

    fn finish(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        self.output.finish(stop)
    }
}

#[cfg(test)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "test signals: small counts and samples in [-1, 1]"
)]
mod tests {
    use std::time::Duration;

    use super::{AudioOutput, CancellationToken, EchoReference, EchoTap, OutputError, Speech};
    use crate::aec::reference::ReferenceReader;

    /// Records what it plays; cancels `stop` halfway when told to.
    #[derive(Debug, Default)]
    struct Recorder {
        played: usize,
        finished: usize,
        cut: bool,
    }

    impl AudioOutput for Recorder {
        fn play(&mut self, _speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
            self.played += 1;
            if self.cut {
                stop.cancel();
            }
            Ok(())
        }

        fn finish(&mut self, _stop: &CancellationToken) -> Result<(), OutputError> {
            self.finished += 1;
            Ok(())
        }
    }

    fn tap(cut: bool) -> (EchoTap<Recorder>, ReferenceReader) {
        let (writer, reader) = EchoReference::new(Duration::from_secs(2));
        let output = Recorder {
            cut,
            ..Recorder::default()
        };
        (EchoTap::new(output, writer), reader)
    }

    fn speech(rate: u32, seconds: f32) -> Speech {
        let len = (rate as f32 * seconds) as usize;
        Speech {
            samples: vec![0.25; len],
            sample_rate: rate,
        }
    }

    #[test]
    fn what_plays_is_in_the_reference_at_16_khz() {
        let (mut tap, mut reader) = tap(false);
        tap.play(&speech(16_000, 0.1), &CancellationToken::new())
            .unwrap();
        assert_eq!(reader.pending(), 1_600);
        let mut block = [0.0; 1_600];
        reader.take(&mut block);
        assert!(block.iter().all(|&x| (x - 0.25).abs() < f32::EPSILON));
        assert_eq!(tap.output.played, 1);

        // 22.05 kHz: the whole sentence at 16 kHz, its end included.
        tap.play(&speech(22_050, 1.0), &CancellationToken::new())
            .unwrap();
        assert_eq!(reader.pending(), 16_000);
    }

    #[test]
    fn a_sentence_cut_by_a_stop_leaves_the_reference() {
        let (mut tap, mut reader) = tap(true);
        tap.play(&speech(16_000, 0.1), &CancellationToken::new())
            .unwrap();
        assert_eq!(reader.pending(), 0);
    }

    #[test]
    fn a_stopped_sentence_is_not_copied() {
        let (mut tap, mut reader) = tap(false);
        let stop = CancellationToken::new();
        stop.cancel();
        tap.play(&speech(16_000, 0.1), &stop).unwrap();
        assert_eq!(reader.pending(), 0);
        assert_eq!(tap.output.played, 1, "the output still decides");
    }

    #[test]
    fn the_end_of_a_speech_reaches_the_output() {
        let (mut tap, _reader) = tap(false);
        tap.finish(&CancellationToken::new()).unwrap();
        assert_eq!(tap.output.finished, 1);
    }

    #[test]
    fn a_part_of_a_sentence_is_copied_like_a_sentence() {
        let (mut tap, mut reader) = tap(false);
        tap.play_part(&speech(16_000, 0.1), &CancellationToken::new())
            .unwrap();
        assert_eq!(reader.pending(), 1_600);
        assert_eq!(tap.output.played, 1);
    }

    #[test]
    fn a_part_cut_by_a_stop_leaves_the_reference() {
        let (mut tap, mut reader) = tap(true);
        tap.play_part(&speech(16_000, 0.1), &CancellationToken::new())
            .unwrap();
        assert_eq!(reader.pending(), 0);
    }
}
