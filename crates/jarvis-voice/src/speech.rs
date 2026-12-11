//! Speech start and end, from a [`Vad`] fed in 32 ms frames, with the last
//! seconds of audio kept in memory (spec §6.1).

use std::time::Duration;

use jarvis_protocol::VoiceEvent;

use crate::history::{AudioHistory, HistoryError};
use crate::vad::{FRAME_SAMPLES, Frame, SAMPLE_RATE, Vad, samples_in};

/// Settings of a [`SpeechDetector`].
///
/// No default on purpose: the values are chosen by the speech detection
/// bench (JAR-84), not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechDetectorSettings {
    /// Audio kept in memory: the last seconds, read back for the beginning
    /// of a sentence and for what came before the wake word. An utterance
    /// is read back whole from [`SpeechEvent::Start`] only while it is
    /// shorter than the history less `pre_speech`: a longer one is read as
    /// it comes.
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
        /// [`detected_at`](SpeechEvent::Start::detected_at), or the first
        /// sample of the stream. Read the utterance from here in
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
            // Not longer than the history, so it fits.
            pre_speech: samples(settings.pre_speech)? as u64,
            speaking: false,
        })
    }

    /// Reads audio at [`SAMPLE_RATE`], mono, in `[-1, 1]`, and appends the
    /// speech starts and ends found in it to `events`.
    pub fn push(&mut self, samples: &[f32], events: &mut Vec<SpeechEvent>) {
        // The history receives each frame just before the model reads it,
        // so a frame's end is `history.received()` and `pre_speech` is still
        // kept when speech is noticed, whatever the block size.
        let mut rest = samples;
        if !self.pending.is_empty() {
            let take = rest.len().min(FRAME_SAMPLES - self.pending.len());
            self.history.push(&rest[..take]);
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
            self.history.push(frame);
            events.extend(self.detect(frame));
        }
        self.history.push(remainder);
        self.pending.extend_from_slice(remainder);
    }

    /// Ends the audio, for example when the microphone stops: speech in
    /// progress ends at the last sample received. The partial frame left is
    /// not read, and the model starts again from silence; the history and
    /// its positions are kept, so the utterance can still be read.
    pub fn finish(&mut self) -> Option<SpeechEvent> {
        self.vad.reset();
        self.pending.clear();
        std::mem::take(&mut self.speaking).then(|| SpeechEvent::End {
            at: self.history.received(),
        })
    }

    /// Ends the audio as [`finish`](Self::finish) does, and forgets it: for
    /// a new stream, after the microphone changed. Positions go on, so a
    /// position read before names no sample of the new stream.
    pub fn reset(&mut self) -> Option<SpeechEvent> {
        let end = self.finish();
        self.history.clear();
        end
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
        let end = self.history.received();
        if speech == self.speaking {
            return None;
        }
        self.speaking = speech;
        Some(if speech {
            SpeechEvent::Start {
                // Still kept: `pre_speech` is at most the history, which
                // holds up to this frame.
                from: end.saturating_sub(self.pre_speech),
                detected_at: end,
            }
        } else {
            SpeechEvent::End { at: end }
        })
    }
}

/// Samples in `duration` at [`SAMPLE_RATE`], for a setting.
fn samples(duration: Duration) -> Result<usize, HistoryError> {
    samples_in(duration, SAMPLE_RATE).ok_or(HistoryError::InvalidSettings {
        reason: "history is too long",
    })
}

#[cfg(test)]
mod tests;
