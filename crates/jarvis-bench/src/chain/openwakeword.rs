//! Jarvis's wake word in the prototype: `jarvis-voice`'s [`WakeListener`]
//! running [`OpenWakeWord`] (JAR-94), openWakeWord's three models through
//! ONNX Runtime, at the default sensitivity, gated by the speech detector as
//! Jarvis gates it.

use std::path::Path;

use jarvis_voice::{
    AudioHistory, OpenWakeWord, SharedSensitivity, SpeechEvent, WakeError, WakeListener, WakeModel,
    WakeSensitivity, WakeWordFiles,
};

use super::listen::WakeWord;
use crate::replay::EngineInfo;

/// openWakeWord, through Jarvis's [`WakeListener`] with `--gate speech`, or
/// on every sample with `--gate always`, where a wake word is counted when a
/// score passes after one that did not.
#[derive(Debug)]
pub struct Oww {
    listener: WakeListener<OpenWakeWord>,
    /// The model of `--gate always`, read without the listener.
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
        let files = WakeWordFiles::in_models(models);
        let sensitivity = WakeSensitivity::default();
        Ok(Self {
            listener: WakeListener::new(
                OpenWakeWord::open(&files)?,
                SharedSensitivity::new(sensitivity),
            ),
            model: OpenWakeWord::open(&files)?,
            sensitivity,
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

    fn hear(&mut self, events: &[SpeechEvent], history: &AudioHistory) -> Option<usize> {
        match self.listener.hear(events, history) {
            Ok(heard) => Some(usize::from(heard.is_some())),
            Err(error) => {
                tracing::warn!(%error, "wake word failed");
                Some(0)
            }
        }
    }
}
