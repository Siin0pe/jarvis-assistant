//! The voice chain's models, read from the manifest and the models folder
//! (`VoiceModels`, the port `jarvis-voice` reads them through), so
//! `jarvis-voice` does not depend on `jarvis-models`. Apart from `voice`,
//! the manifest's vocabulary, so the manifest never imports what reads the
//! disk.

use std::path::PathBuf;

use jarvis_protocol::{RecognitionModel, VoiceModelSpec, VoiceModels, VoiceModelsError};

use crate::{Manifest, ModelsError, installed};

/// The speech detection model (ADR-0033) and its file.
const VAD_MODEL: &str = "silero-vad-v6";
const VAD_FILE: &str = "silero_vad.onnx";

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
