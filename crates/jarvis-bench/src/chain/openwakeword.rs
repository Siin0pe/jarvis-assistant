//! Jarvis's wake word in the prototype: `jarvis-voice`'s [`WakeListener`]
//! running [`OpenWakeWord`] (JAR-94), openWakeWord's three models through
//! ONNX Runtime, then the user's verifier when one is given (JAR-130), at the
//! default sensitivity, gated by the speech detector as Jarvis gates it.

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
    /// The models of `models.lock` in the models folder `models`, and the
    /// verifier in `verifier`, a folder, when given.
    ///
    /// # Errors
    ///
    /// [`WakeError::ModelNotFound`] when a verifier folder was given without
    /// the verifier in it: the app runs without it, but a bench that asked
    /// for it would measure the classifier alone.
    pub fn files(models: &Path, verifier: Option<&Path>) -> Result<WakeWordFiles, WakeError> {
        let files = WakeWordFiles::in_models(models).with_verifier_in(verifier);
        match files.verifier.as_ref().filter(|path| !path.is_file()) {
            Some(path) => Err(WakeError::ModelNotFound { path: path.clone() }),
            None => Ok(files),
        }
    }

    /// Loads `files`.
    ///
    /// # Errors
    ///
    /// When ONNX Runtime or a model cannot be loaded.
    pub fn open(files: &WakeWordFiles) -> Result<Self, WakeError> {
        let sensitivity = WakeSensitivity::default();
        Ok(Self {
            listener: WakeListener::new(
                OpenWakeWord::open(files)?,
                SharedSensitivity::new(sensitivity),
            ),
            model: OpenWakeWord::open(files)?,
            sensitivity,
            scores: Vec::new(),
            passing: false,
        })
    }

    /// What the report says of it.
    #[must_use]
    pub fn info(files: &WakeWordFiles) -> EngineInfo {
        let classifier = crate::engines::model_name(&files.classifier);
        EngineInfo {
            name: "openwakeword-ort".to_owned(),
            model: match &files.verifier {
                Some(verifier) => {
                    format!("{classifier} + {}", crate::engines::model_name(verifier))
                }
                None => classifier,
            },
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
        let stage = self.model.stage();
        for &score in &self.scores {
            let passes = self.sensitivity.wakes(stage, score);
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
