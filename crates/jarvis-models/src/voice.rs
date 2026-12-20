//! The voices of speech synthesis the manifest lists: a model
//! Jarvis speaks with says so in a `[models.voice]` table, with its
//! language. `jarvis-voice` builds its catalog of voices from them, so a
//! new voice is a manifest entry, never code.
//!
//! ```toml
//! [[models]]
//! id = "pocket-tts-fr-estelle"
//! app = "voice"
//! # …
//!
//! [models.voice]
//! name = "Estelle"
//! lang = "fr"
//! engine = "pocket"
//! speaker = 0
//! ```

use std::path::PathBuf;

pub use jarvis_protocol::VoiceEngine;
use jarvis_protocol::{Lang, RecognitionModel, VoiceModelSpec, VoiceModels, VoiceModelsError};
use serde::{Deserialize, Serialize};

use crate::{Manifest, ModelsError, installed};

/// The speech detection model (ADR-0033) and its file.
const VAD_MODEL: &str = "silero-vad-v6";
const VAD_FILE: &str = "silero_vad.onnx";

/// How a model speaks: the language it reads and the engine that runs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Voice {
    /// The name the settings show, as « Estelle » (`voice.list`):
    /// written in the manifest, never made from the model's id.
    pub name: String,
    /// The language the voice reads. A voice reads one language.
    pub lang: Lang,
    /// The engine that runs the model.
    pub engine: VoiceEngine,
    /// The speaker id in the model: 0 for a model with a single speaker.
    pub speaker: u32,
}

/// Adapter implementing [`VoiceModels`] over a [`Manifest`] (bundled by
/// default) and a models directory on disk, so `jarvis-voice` does not
/// depend on `jarvis-models`.
#[derive(Debug, Clone)]
pub struct ManifestVoiceModels {
    models_dir: PathBuf,
    manifest: Option<Manifest>,
}

impl ManifestVoiceModels {
    /// Reads the bundled `models.lock` manifest against `models_dir`.
    #[must_use]
    pub fn bundled(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
            manifest: None,
        }
    }

    /// Reads an explicit `manifest` (for tests) against `models_dir`.
    #[must_use]
    pub fn with_manifest(models_dir: impl Into<PathBuf>, manifest: Manifest) -> Self {
        Self {
            models_dir: models_dir.into(),
            manifest: Some(manifest),
        }
    }

    fn load_manifest(&self) -> Result<Manifest, VoiceModelsError> {
        match &self.manifest {
            Some(manifest) => Ok(manifest.clone()),
            None => {
                Manifest::bundled().map_err(|error| VoiceModelsError::Manifest(error.to_string()))
            }
        }
    }
}

impl VoiceModels for ManifestVoiceModels {
    fn voices(&self) -> Result<Vec<VoiceModelSpec>, VoiceModelsError> {
        Ok(self
            .load_manifest()?
            .voices()
            .map(|(model, voice)| VoiceModelSpec {
                id: model.id.clone(),
                name: voice.name.clone(),
                lang: voice.lang,
                engine: voice.engine,
                speaker: voice.speaker,
                dir: model.dir_in(&self.models_dir),
            })
            .collect())
    }

    fn voice_installed(&self, id: &str) -> Result<bool, VoiceModelsError> {
        let manifest = self.load_manifest()?;
        let model = manifest
            .model(id)
            .map_err(|error| VoiceModelsError::Manifest(error.to_string()))?;
        installed(&self.models_dir, model).map_err(|error| match error {
            ModelsError::Io { path, source } => VoiceModelsError::Io {
                path,
                reason: source.to_string(),
            },
            other => VoiceModelsError::Manifest(other.to_string()),
        })
    }

    fn vad_file(&self) -> Result<PathBuf, VoiceModelsError> {
        let manifest = self.load_manifest()?;
        Ok(manifest
            .model(VAD_MODEL)
            .map_err(|error| VoiceModelsError::Manifest(error.to_string()))?
            .dir_in(&self.models_dir)
            .join(VAD_FILE))
    }

    fn recognition_installed(&self, model: RecognitionModel) -> bool {
        self.load_manifest()
            .ok()
            .and_then(|manifest| manifest.model(model.model_id()).ok().cloned())
            .is_some_and(|entry| installed(&self.models_dir, &entry).unwrap_or(false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_is_read_with_its_language() {
        let voice: Voice =
            toml::from_str("name = \"Ann\"\nlang = \"en\"\nengine = \"pocket\"\nspeaker = 3\n")
                .unwrap();
        assert_eq!(
            voice,
            Voice {
                name: "Ann".to_owned(),
                lang: Lang::En,
                engine: VoiceEngine::Pocket,
                speaker: 3
            }
        );
    }

    #[test]
    fn a_voice_jarvis_cannot_read_is_refused() {
        for voice in [
            // Unknown language, engine or field; a missing speaker or name.
            "name = \"A\"\nlang = \"de\"\nengine = \"pocket\"\nspeaker = 0",
            "name = \"A\"\nlang = \"fr\"\nengine = \"piper\"\nspeaker = 0",
            "name = \"A\"\nlang = \"fr\"\nengine = \"pocket\"\nspeaker = 0\ndefault = true",
            "name = \"A\"\nlang = \"fr\"\nengine = \"pocket\"",
            "name = \"A\"\nlang = \"fr\"\nengine = \"pocket\"\nspeaker = -1",
            "lang = \"fr\"\nengine = \"pocket\"\nspeaker = 0",
        ] {
            assert!(toml::from_str::<Voice>(voice).is_err(), "{voice}");
        }
    }
}
