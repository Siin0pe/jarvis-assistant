//! Port through which the voice chain reads installed voice, VAD and
//! recognition models without depending on `jarvis-models` directly.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::voice::{Lang, RecognitionModel};

/// The engines that run a voice: only ones that read text without a GPL
/// phonemizer (ADR-0042).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum VoiceEngine {
    /// Kyutai's Pocket TTS, which reads text through its own tokenizer:
    /// its folder holds `model.safetensors`, `tokenizer.json` and one
    /// predefined voice state, `<voice>.safetensors` (ADR-0042). `jarvis-voice`
    /// runs it through Kyutai's own model code, vendored in `vendor/`.
    Pocket,
}

/// One voice entry resolved from the model manifest for `jarvis-voice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceModelSpec {
    /// Its id in `models.lock` (`CoreSettings.voices`).
    pub id: String,
    /// Display name shown in settings (`voice.list`).
    pub name: String,
    /// Language spoken by this voice.
    pub lang: Lang,
    /// Synthesis engine that runs it.
    pub engine: VoiceEngine,
    /// Speaker id in the model.
    pub speaker: u32,
    /// Installed model folder (`<models>/<id>/`).
    pub dir: PathBuf,
}

/// Why voice models could not be read from the manifest or disk.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum VoiceModelsError {
    /// The manifest could not be parsed or lacked a required entry.
    #[error("{0}")]
    Manifest(String),
    /// A model folder on disk could not be read.
    #[error("cannot read the model folder {}: {reason}", .path.display())]
    Io {
        /// The folder that failed to read.
        path: PathBuf,
        /// The system's reason.
        reason: String,
    },
}

/// Port giving `jarvis-voice` the voices, VAD file and recognition-model
/// installation status without coupling it to `jarvis-models`.
pub trait VoiceModels: Send + Sync {
    /// Every voice listed in the manifest, with its directory under `models_dir`.
    ///
    /// # Errors
    ///
    /// [`VoiceModelsError::Manifest`] when the manifest cannot be read.
    fn voices(&self) -> Result<Vec<VoiceModelSpec>, VoiceModelsError>;

    /// Whether the voice with `id` is installed on disk.
    ///
    /// # Errors
    ///
    /// [`VoiceModelsError::Manifest`] when the manifest lacks `id`, or
    /// [`VoiceModelsError::Io`] when the folder cannot be read.
    fn voice_installed(&self, id: &str) -> Result<bool, VoiceModelsError>;

    /// Path to the speech detector model file (`silero_vad.onnx`).
    ///
    /// # Errors
    ///
    /// [`VoiceModelsError::Manifest`] when the VAD model is missing from the manifest.
    fn vad_file(&self) -> Result<PathBuf, VoiceModelsError>;

    /// Whether `model`'s recognition files are installed on disk.
    fn recognition_installed(&self, model: RecognitionModel) -> bool;
}
