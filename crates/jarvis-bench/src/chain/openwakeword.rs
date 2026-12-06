//! Jarvis's wake word in the prototype: `jarvis-voice`'s [`OpenWakeWord`]
//! (JAR-94), openWakeWord's three models through ONNX Runtime, judged at
//! the default sensitivity.

use std::path::Path;

use jarvis_voice::{OpenWakeWord, WakeError, WakeModel, WakeSensitivity, WakeWordFiles};

use super::listen::WakeWord;
use crate::replay::EngineInfo;

/// `CoreSettings::wake_threshold`'s default: a score of 0.5.
const DEFAULT_SENSITIVITY: u8 = 50;

/// openWakeWord scoring every 80 ms; a wake word is counted when a score
/// passes after one that did not.
#[derive(Debug)]
pub struct Oww {
    model: OpenWakeWord,
    sensitivity: WakeSensitivity,
    scores: Vec<f32>,
    passing: bool,
}

impl Oww {
    /// Loads the models of `models.lock` from the models folder `models`.
    ///
    /// # Errors
    ///
    /// When ONNX Runtime or a model cannot be loaded.
    pub fn open(models: &Path) -> Result<Self, WakeError> {
        Ok(Self {
            model: OpenWakeWord::open(&WakeWordFiles::in_models(models))?,
            sensitivity: WakeSensitivity::new(DEFAULT_SENSITIVITY),
            scores: Vec::new(),
            passing: false,
        })
    }

    /// What the report says of it.
    #[must_use]
    pub fn info(models: &Path) -> EngineInfo {
        EngineInfo {
            name: "openwakeword-ort".to_owned(),
            model: crate::engines::model_name(&WakeWordFiles::in_models(models).classifier),
            version: "ort 2.0.0-rc.15".to_owned(),
            threads: 1,
        }
    }
}

impl WakeWord for Oww {
    fn push(&mut self, samples: &[f32]) -> usize {
        self.scores.clear();
        if let Err(error) = self.model.score(samples, &mut self.scores) {
            tracing::warn!(%error, "wake word failed");
            return 0;
        }
        let mut heard = 0;
        for &score in &self.scores {
            let passes = self.sensitivity.wakes(score);
            if passes && !self.passing {
                heard += 1;
            }
            self.passing = passes;
        }
        heard
    }
}
