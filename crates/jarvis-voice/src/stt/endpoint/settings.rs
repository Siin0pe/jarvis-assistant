//! The silences that end an utterance, checked and counted in samples.

use std::time::Duration;

use super::state::Limits;
use crate::silero::SileroVadSettings;
use crate::stt::model::TransducerSettings;
use crate::stt::ports::SttError;
use crate::vad::{SAMPLE_RATE, samples_in};

/// Silence that ends an utterance whose text stops in the middle of a
/// sentence: long enough to look for a word, to be measured on spontaneous
/// speech (`docs/rules/numbers.md`).
const UNFINISHED_SILENCE: Duration = Duration::from_secs(2);

/// The silences that end an utterance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EndpointSettings {
    /// Silence after speech with text that ends the utterance.
    pub end_silence: Duration,
    /// The same silence after a text that stops in the middle of a sentence
    /// (« Mets un minuteur de… »): the user looks for a word. « oui,
    /// supprime le » is whole (ADR-0133, point 8).
    pub unfinished_silence: Duration,
    /// Silence that drops an utterance in which nothing was recognized: a
    /// cough, a noise.
    pub silence_without_text: Duration,
    /// Longest utterance, counted from its first speech: longer speech is
    /// sent as it is, cut where it stands.
    pub max_utterance: Duration,
    /// Silence the speech detector waits for before it reports an end: the
    /// speech itself ended this long before
    /// [`SpeechEvent::End`](crate::speech::SpeechEvent::End)'s position. The
    /// detector's `min_silence`.
    pub detector_silence: Duration,
    /// Speech the detector waits for before it reports a start: speech that
    /// resumes after a pause is known only this long after it resumed. The
    /// end waits for it on top of `end_silence`, or a pause just shorter
    /// than `end_silence` would cut the sentence before the detector says
    /// the user went on. The detector's `min_speech`.
    pub detector_start: Duration,
}

impl EndpointSettings {
    /// The values of [ADR-0034] point 1, the bench's: 800 ms of
    /// silence end an utterance, 2.4 s drop one without text, 20 s at
    /// most; the same as the recognizer's own rules
    /// ([`TransducerSettings::NEMOTRON`]). The detector's delays come from
    /// the settings it runs with: with [ADR-0033]'s, it reports an end after
    /// 500 ms of silence and a start after 250 ms of speech, so
    /// `voice.final` comes 1.05 s after the end of speech, which it
    /// carries. A text that stops in the middle of a sentence ends after
    /// 2 s instead (ADR-0133), so its `voice.final` comes 2.25 s after.
    ///
    /// [ADR-0033]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0033-silero-vad-v6.md
    /// [ADR-0034]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0034-voice-models.md
    #[must_use]
    pub const fn with_detector(detector: &SileroVadSettings) -> Self {
        Self {
            end_silence: TransducerSettings::NEMOTRON.end_silence,
            unfinished_silence: UNFINISHED_SILENCE,
            silence_without_text: TransducerSettings::NEMOTRON.silence_without_text,
            max_utterance: TransducerSettings::NEMOTRON.max_utterance,
            detector_silence: detector.min_silence,
            detector_start: detector.min_speech,
        }
    }

    /// The settings in samples.
    pub(super) fn in_samples(&self) -> Result<Limits, SttError> {
        if self.end_silence.is_zero() || self.silence_without_text.is_zero() {
            return Err(SttError::InvalidSettings {
                reason: "end_silence and silence_without_text must be longer than zero",
            });
        }
        if self.unfinished_silence < self.end_silence {
            return Err(SttError::InvalidSettings {
                reason: "unfinished_silence must be at least end_silence",
            });
        }
        if self.max_utterance <= self.unfinished_silence {
            return Err(SttError::InvalidSettings {
                reason: "max_utterance must be longer than unfinished_silence",
            });
        }
        let samples = |duration: Duration| {
            samples_in(duration, SAMPLE_RATE)
                .map(|n| n as u64)
                .ok_or(SttError::InvalidSettings {
                    reason: "an endpoint duration is too long",
                })
        };
        Ok(Limits {
            end_wait: samples(self.end_silence.saturating_add(self.detector_start))?,
            unfinished_wait: samples(self.unfinished_silence.saturating_add(self.detector_start))?,
            silence_without_text: samples(self.silence_without_text)?,
            max_utterance: samples(self.max_utterance)?,
            detector_silence: samples(self.detector_silence)?,
            detector_start: samples(self.detector_start)?,
        })
    }

    /// How long after the last speech an utterance has ended or was dropped,
    /// whatever its text: the longest of the silences, each with the
    /// detector's delays. Saturating, so a duration past what a sample count
    /// holds stays a value (such settings are refused).
    pub(crate) fn longest_quiet(&self) -> Duration {
        self.silence_without_text
            .max(self.unfinished_silence.saturating_add(self.detector_start))
            .saturating_add(self.detector_silence)
    }
}
