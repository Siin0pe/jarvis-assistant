//! Speech start and end, from a [`Vad`] fed in 32 ms frames, with the last
//! seconds of audio kept in memory (spec §6.1).

use std::time::Duration;

use jarvis_protocol::VoiceEvent;

use crate::history::{AudioHistory, HistoryError};
use crate::vad::{FRAME_SAMPLES, Frame, SAMPLE_RATE, Vad};

/// Settings of a [`SpeechDetector`].
///
/// No default on purpose: the values are chosen by the speech detection
/// bench (JAR-84), not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechDetectorSettings {
    /// Audio kept in memory: the last seconds, read back for the beginning
    /// of a sentence and for what came before the wake word.
    pub history: Duration,
    /// Audio before the frame where the [`Vad`] noticed speech that belongs
    /// to the utterance: the model notices speech only after its shortest
    /// speech, and a sentence's first sound is quiet. At most
    /// [`history`](Self::history).
    pub pre_speech: Duration,
}

/// A change of voice activity. Positions count samples at [`SAMPLE_RATE`]
/// since the detector started, as [`AudioHistory`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpeechEvent {
    /// Speech started: `voice.speech_start`.
    Start {
        /// Where the utterance starts: `pre_speech` before
        /// [`detected_at`](SpeechEvent::Start::detected_at), or the oldest
        /// sample kept. Read the utterance from here in
        /// [`SpeechDetector::history`].
        from: u64,
        /// End of the frame where the [`Vad`] noticed speech.
        detected_at: u64,
    },
    /// Speech ended.
    End {
        /// End of the frame where the [`Vad`] noticed the silence; the
        /// speech itself ended the model's silence earlier. Or the end of the
        /// audio, for speech cut by [`SpeechDetector::finish`].
        at: u64,
    },
}

impl SpeechEvent {
    /// The event the core receives, if any: `voice.speech_start` for a
    /// start. The end of an utterance reaches the core as `voice.final`,
    /// with its transcript (JAR-13).
    #[must_use]
    pub fn voice_event(self) -> Option<VoiceEvent> {
        match self {
            Self::Start { .. } => Some(VoiceEvent::SpeechStart),
            Self::End { .. } => None,
        }
    }
}

/// Finds speech starts and ends in 16 kHz mono audio, and keeps the last
/// seconds of it.
///
/// The audio comes in blocks of any size ([`AudioCapture::read`]); the
/// detector cuts it in [`Frame`]s of 32 ms for the [`Vad`].
///
/// [`AudioCapture::read`]: crate::AudioCapture::read
#[derive(Debug)]
pub struct SpeechDetector<V> {
    vad: V,
    history: AudioHistory,
    /// Samples of the next frame, fewer than [`FRAME_SAMPLES`].
    pending: Vec<f32>,
    /// Frames given to the [`Vad`].
    frames: u64,
    pre_speech: u64,
    speaking: bool,
}

impl<V: Vad> SpeechDetector<V> {
    /// A detector reading `vad`'s answers.
    ///
    /// # Errors
    ///
    /// [`HistoryError::InvalidSettings`] when the history holds no sample or
    /// `pre_speech` is longer than the history.
    pub fn new(vad: V, settings: &SpeechDetectorSettings) -> Result<Self, HistoryError> {
        if settings.pre_speech > settings.history {
            return Err(HistoryError::InvalidSettings {
                reason: "pre_speech must not be longer than history",
            });
        }
        let capacity = samples(settings.history)?;
        Ok(Self {
            vad,
            history: AudioHistory::new(capacity)?,
            pending: Vec::with_capacity(FRAME_SAMPLES),
            frames: 0,
            // Not longer than the history, so it fits.
            pre_speech: samples(settings.pre_speech)? as u64,
            speaking: false,
        })
    }

    /// Reads audio at [`SAMPLE_RATE`], mono, in `[-1, 1]`, and appends the
    /// speech starts and ends found in it to `events`.
    pub fn push(&mut self, samples: &[f32], events: &mut Vec<SpeechEvent>) {
        self.history.push(samples);
        let mut rest = samples;
        if !self.pending.is_empty() {
            let take = rest.len().min(FRAME_SAMPLES - self.pending.len());
            self.pending.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            let Ok(frame) = <Frame>::try_from(self.pending.as_slice()) else {
                // Still short of a frame: `rest` is empty.
                return;
            };
            self.pending.clear();
            events.extend(self.detect(&frame));
        }
        let (frames, remainder) = rest.as_chunks::<FRAME_SAMPLES>();
        for frame in frames {
            events.extend(self.detect(frame));
        }
        self.pending.extend_from_slice(remainder);
    }

    /// Ends the audio, for example when the microphone stops: speech in
    /// progress ends at the last sample received. The partial frame left is
    /// not read.
    pub fn finish(&mut self) -> Option<SpeechEvent> {
        self.pending.clear();
        std::mem::take(&mut self.speaking).then(|| SpeechEvent::End {
            at: self.history.received(),
        })
    }

    /// Forgets the audio and the model's state: positions start again from
    /// zero. For a new stream, after the microphone changed.
    pub fn reset(&mut self) {
        self.vad.reset();
        self.history.clear();
        self.pending.clear();
        self.frames = 0;
        self.speaking = false;
    }

    /// Whether speech is going on.
    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.speaking
    }

    /// The last seconds of audio.
    #[must_use]
    pub fn history(&self) -> &AudioHistory {
        &self.history
    }

    fn detect(&mut self, frame: &Frame) -> Option<SpeechEvent> {
        let speech = self.vad.detect(frame);
        self.frames += 1;
        let end = self.frames * FRAME_SAMPLES as u64;
        if speech == self.speaking {
            return None;
        }
        self.speaking = speech;
        Some(if speech {
            SpeechEvent::Start {
                from: end
                    .saturating_sub(self.pre_speech)
                    .max(self.history.oldest()),
                detected_at: end,
            }
        } else {
            SpeechEvent::End { at: end }
        })
    }
}

/// Samples in `duration` at [`SAMPLE_RATE`], rounded down.
fn samples(duration: Duration) -> Result<usize, HistoryError> {
    let samples = duration.as_micros() * u128::from(SAMPLE_RATE) / 1_000_000;
    usize::try_from(samples).map_err(|_| HistoryError::InvalidSettings {
        reason: "history is too long",
    })
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::time::Duration;

    use jarvis_protocol::VoiceEvent;

    use super::{SpeechDetector, SpeechDetectorSettings, SpeechEvent};
    use crate::history::HistoryError;
    use crate::vad::{FRAME_SAMPLES, Frame, Vad};

    /// A model that answers from a script, one answer per frame, and records
    /// the first sample of each frame it reads.
    #[derive(Debug, Default)]
    struct Scripted {
        answers: VecDeque<bool>,
        firsts: Vec<f32>,
        resets: usize,
    }

    impl Scripted {
        fn new(answers: &[bool]) -> Self {
            Self {
                answers: answers.iter().copied().collect(),
                ..Self::default()
            }
        }
    }

    impl Vad for Scripted {
        fn detect(&mut self, frame: &Frame) -> bool {
            self.firsts.push(frame[0]);
            self.answers.pop_front().unwrap_or(false)
        }

        fn reset(&mut self) {
            self.resets += 1;
        }
    }

    const FRAME: u64 = FRAME_SAMPLES as u64;

    fn settings(history_ms: u64, pre_speech_ms: u64) -> SpeechDetectorSettings {
        SpeechDetectorSettings {
            history: Duration::from_millis(history_ms),
            pre_speech: Duration::from_millis(pre_speech_ms),
        }
    }

    /// Sample `i` has the value `i`, so a frame's first sample names it.
    #[expect(clippy::cast_precision_loss, reason = "small test values")]
    fn ramp(range: std::ops::Range<u64>) -> Vec<f32> {
        range.map(|i| i as f32).collect()
    }

    fn run(detector: &mut SpeechDetector<Scripted>, samples: &[f32]) -> Vec<SpeechEvent> {
        let mut events = Vec::new();
        detector.push(samples, &mut events);
        events
    }

    #[test]
    fn pre_speech_longer_than_the_history_is_refused() {
        let error = SpeechDetector::new(Scripted::default(), &settings(100, 200))
            .expect_err("pre_speech > history");
        assert!(matches!(error, HistoryError::InvalidSettings { .. }));
        let error = SpeechDetector::new(Scripted::default(), &settings(0, 0))
            .expect_err("an empty history");
        assert!(matches!(error, HistoryError::InvalidSettings { .. }));
    }

    #[test]
    fn blocks_of_any_size_become_whole_frames_in_order() {
        let mut detector =
            SpeechDetector::new(Scripted::default(), &settings(1_000, 0)).expect("settings");
        let mut start = 0;
        // 100 ms blocks of a 44.1 kHz capture resampled, a one-sample block,
        // and a block of several frames.
        for size in [1_600, 1_600, 1, 2_047, 3 * FRAME] {
            run(&mut detector, &ramp(start..start + size));
            start += size;
        }
        let expected: Vec<f32> = ramp(0..start / FRAME).iter().map(|i| i * 512.0).collect();
        assert_eq!(detector.vad.firsts, expected);
        assert_eq!(
            detector.pending.len(),
            usize::try_from(start % FRAME).expect("small")
        );
    }

    #[test]
    fn start_and_end_are_reported_once_at_their_frame() {
        // 3 frames of silence, 4 of speech, 2 of silence.
        let script = [false, false, false, true, true, true, true, false, false];
        let mut detector =
            SpeechDetector::new(Scripted::new(&script), &settings(1_000, 64)).expect("settings");
        let events = run(&mut detector, &ramp(0..9 * FRAME));
        assert_eq!(
            events,
            [
                SpeechEvent::Start {
                    from: 4 * FRAME - 1_024,
                    detected_at: 4 * FRAME
                },
                SpeechEvent::End { at: 8 * FRAME },
            ]
        );
        assert!(!detector.is_speaking());
    }

    /// The utterance read from the history starts `pre_speech` before the
    /// frame where speech was noticed: the beginning of the sentence is
    /// kept.
    #[test]
    fn the_beginning_of_the_sentence_is_read_back() {
        let script = [false, false, false, false, true];
        let mut detector =
            SpeechDetector::new(Scripted::new(&script), &settings(500, 96)).expect("settings");
        let events = run(&mut detector, &ramp(0..5 * FRAME + 100));
        let [SpeechEvent::Start { from, .. }] = events[..] else {
            panic!("{events:?}");
        };
        assert_eq!(from, 5 * FRAME - 1_536);
        let mut utterance = Vec::new();
        let history = detector.history();
        history
            .read(from..history.received(), &mut utterance)
            .expect("kept");
        assert_eq!(utterance, ramp(from..5 * FRAME + 100));
    }

    #[test]
    fn the_start_never_reaches_before_the_oldest_sample_kept() {
        let script = [false, false, false, false, false, true];
        // A history of 64 ms (two frames) and as much before the speech.
        let mut detector =
            SpeechDetector::new(Scripted::new(&script), &settings(64, 64)).expect("settings");
        let events = run(&mut detector, &ramp(0..6 * FRAME + 300));
        let oldest = detector.history().oldest();
        assert_eq!(oldest, 6 * FRAME + 300 - 2 * FRAME);
        assert_eq!(
            events,
            [SpeechEvent::Start {
                from: oldest,
                detected_at: 6 * FRAME
            }]
        );
    }

    #[test]
    fn finish_ends_speech_in_progress_once() {
        let mut detector =
            SpeechDetector::new(Scripted::new(&[true]), &settings(1_000, 0)).expect("settings");
        run(&mut detector, &ramp(0..FRAME + 10));
        assert!(detector.is_speaking());
        assert_eq!(detector.finish(), Some(SpeechEvent::End { at: FRAME + 10 }));
        assert_eq!(detector.finish(), None);
    }

    #[test]
    fn reset_forgets_the_stream_and_the_model() {
        let mut detector =
            SpeechDetector::new(Scripted::new(&[true]), &settings(1_000, 0)).expect("settings");
        run(&mut detector, &ramp(0..FRAME + 10));
        detector.reset();
        assert_eq!(detector.vad.resets, 1);
        assert!(!detector.is_speaking());
        assert_eq!(detector.history().received(), 0);
        // The 10 samples left over are not joined to the new stream.
        run(&mut detector, &ramp(100..100 + FRAME));
        assert_eq!(detector.vad.firsts, [0.0, 100.0]);
    }

    #[test]
    fn a_start_is_voice_speech_start() {
        let start = SpeechEvent::Start {
            from: 0,
            detected_at: FRAME,
        };
        assert_eq!(start.voice_event(), Some(VoiceEvent::SpeechStart));
        assert_eq!(SpeechEvent::End { at: FRAME }.voice_event(), None);
    }
}
