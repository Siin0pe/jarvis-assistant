//! A voice that costs a known time and gives speech of a known length,
//! silent or at a constant level: it takes the speech benches through every
//! step without a model.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::Lang;
use jarvis_voice::clock::Clock;
use jarvis_voice::{Speech, TtsEngine, TtsError};

/// Sample rate of the fake voice's speech, in hertz: Pocket TTS's.
pub const FAKE_SAMPLE_RATE: u32 = 24_000;

/// A [`TtsEngine`] that sleeps for its cost and returns silence, or a
/// constant level.
#[derive(Debug, Clone)]
pub struct FakeVoice {
    fixed_cost: Duration,
    cost_per_char: Duration,
    audio_per_char: Duration,
    fixed_audio: Duration,
    level: f32,
    failing_on: Option<String>,
    /// The clock its cost is simulated on: `None` sleeps for real, as the
    /// benches do; a test gives a manual one (JAR-129).
    clock: Option<Arc<dyn Clock>>,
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
            level: 0.0,
            failing_on: None,
            clock: None,
        }
    }

    /// Simulates its cost on `clock` instead of sleeping for real: a test
    /// then measures it exactly, whatever the machine's load (JAR-129).
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// Adds `audio` of speech to every sentence, whatever its length.
    #[must_use]
    pub fn with_fixed_audio(mut self, audio: Duration) -> Self {
        self.fixed_audio = audio;
        self
    }

    /// Fills the speech with `level` instead of silence: a device can then
    /// tell when it stops sounding (the stop bench, JAR-87).
    #[must_use]
    pub fn with_level(mut self, level: f32) -> Self {
        self.level = level;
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
        let cost = self.fixed_cost + self.cost_per_char * chars;
        match &self.clock {
            Some(clock) => clock.sleep(cost),
            None => std::thread::sleep(cost),
        }
        let audio = self.fixed_audio + self.audio_per_char * chars;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few seconds of audio, rounded to a whole sample"
        )]
        let samples = (audio.as_secs_f64() * f64::from(FAKE_SAMPLE_RATE)).round() as usize;
        Ok(Speech {
            samples: vec![self.level; samples],
            sample_rate: FAKE_SAMPLE_RATE,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::ManualClock;

    #[test]
    fn costs_and_speaks_what_it_is_told() {
        // The cost on a manual clock: exact, whatever the machine's load
        // (JAR-129).
        let clock = Arc::new(ManualClock::new());
        let mut voice = FakeVoice::new(
            Duration::from_millis(20),
            Duration::from_millis(1),
            Duration::from_millis(10),
        )
        .with_fixed_audio(Duration::from_millis(100))
        .with_clock(Arc::clone(&clock) as Arc<dyn Clock>);
        let speech = voice.synthesize("Oui.", Lang::Fr).unwrap();
        // 20 ms + 4 × 1 ms.
        assert_eq!(clock.now(), Duration::from_millis(24));
        // 100 ms + 4 × 10 ms at 24 kHz.
        assert_eq!(speech.samples.len(), 3_360);
        assert_eq!(speech.sample_rate, FAKE_SAMPLE_RATE);
        assert!(speech.samples.iter().all(|s| *s == 0.0));
        let loud = voice.with_level(0.25).synthesize("Oui.", Lang::Fr).unwrap();
        assert!(
            loud.samples
                .iter()
                .all(|s| (*s - 0.25).abs() < f32::EPSILON)
        );
    }
}
