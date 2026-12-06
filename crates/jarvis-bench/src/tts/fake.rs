//! A voice that costs a known time and gives silence of a known length: it
//! takes the speech bench through every step without a model.

use std::time::Duration;

use jarvis_protocol::Lang;
use jarvis_voice::{Speech, TtsEngine, TtsError};

/// Sample rate of the fake voice's speech, in hertz: Pocket TTS's.
pub const FAKE_SAMPLE_RATE: u32 = 24_000;

/// A [`TtsEngine`] that sleeps for its cost and returns silence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeVoice {
    fixed_cost: Duration,
    cost_per_char: Duration,
    audio_per_char: Duration,
    fixed_audio: Duration,
    failing_on: Option<String>,
}

impl FakeVoice {
    /// A voice that takes `fixed_cost` plus `cost_per_char` per character
    /// to synthesize a sentence, and gives `audio_per_char` of speech per
    /// character.
    #[must_use]
    pub fn new(fixed_cost: Duration, cost_per_char: Duration, audio_per_char: Duration) -> Self {
        Self {
            fixed_cost,
            cost_per_char,
            audio_per_char,
            fixed_audio: Duration::ZERO,
            failing_on: None,
        }
    }

    /// Adds `audio` of speech to every sentence, whatever its length.
    #[must_use]
    pub fn with_fixed_audio(mut self, audio: Duration) -> Self {
        self.fixed_audio = audio;
        self
    }

    /// Fails on the sentence `text`, as an engine error.
    #[must_use]
    pub fn failing_on(mut self, text: &str) -> Self {
        self.failing_on = Some(text.to_owned());
        self
    }
}

impl TtsEngine for FakeVoice {
    fn synthesize(&mut self, text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        if self.failing_on.as_deref() == Some(text) {
            return Err(TtsError::Synthesis("the fake voice fails here".to_owned()));
        }
        let chars = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
        std::thread::sleep(self.fixed_cost + self.cost_per_char * chars);
        let audio = self.fixed_audio + self.audio_per_char * chars;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few seconds of audio, rounded to a whole sample"
        )]
        let samples = (audio.as_secs_f64() * f64::from(FAKE_SAMPLE_RATE)).round() as usize;
        Ok(Speech {
            samples: vec![0.0; samples],
            sample_rate: FAKE_SAMPLE_RATE,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn costs_and_speaks_what_it_is_told() {
        let mut voice = FakeVoice::new(
            Duration::from_millis(20),
            Duration::from_millis(1),
            Duration::from_millis(10),
        )
        .with_fixed_audio(Duration::from_millis(100));
        let started = Instant::now();
        let speech = voice.synthesize("Oui.", Lang::Fr).unwrap();
        assert!(started.elapsed() >= Duration::from_millis(24));
        // 100 ms + 4 × 10 ms at 24 kHz.
        assert_eq!(speech.samples.len(), 3_360);
        assert_eq!(speech.sample_rate, FAKE_SAMPLE_RATE);
    }
}
