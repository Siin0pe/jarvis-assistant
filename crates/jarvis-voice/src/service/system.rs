//! The real parts of the voice chain: the voices and the speech detector
//! of `models.lock`, installed under `<data>/models/`, the system's
//! loudspeaker and microphones.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use jarvis_models::Manifest;
use jarvis_protocol::Lang;

use super::listening::{MAX_SPEECH, MIN_SILENCE};
use super::ports::{ListeningParts, SpeechParts, VoiceParts, VoiceStartError};
use crate::capture::SystemAudio;
use crate::silero::{SileroVad, SileroVadSettings};
use crate::tts::{SherpaSettings, SystemOutput, VoiceCatalog, Voices};

/// Inference threads of each voice (ADR-0032).
const VOICE_THREADS: u32 = 2;

/// The speech detection model (ADR-0033) and its file.
const VAD_MODEL: &str = "silero-vad-v6";
const VAD_FILE: &str = "silero_vad.onnx";

/// Silero VAD's settings (ADR-0033, the bench of JAR-84).
fn vad_settings() -> SileroVadSettings {
    SileroVadSettings {
        threshold: 0.5,
        min_silence: MIN_SILENCE,
        min_speech: std::time::Duration::from_millis(250),
        max_speech: MAX_SPEECH,
        threads: 1,
    }
}

/// The system's voice chain, on the models installed in `models_dir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemVoice {
    models_dir: PathBuf,
}

impl SystemVoice {
    /// The voice chain on the models of `models_dir` (`<data>/models/`).
    #[must_use]
    pub fn new(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
        }
    }
}

fn manifest() -> Result<Manifest, VoiceStartError> {
    Manifest::bundled().map_err(|error| VoiceStartError::Manifest(error.to_string()))
}

impl VoiceParts for SystemVoice {
    fn speech(&self, voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        let catalog = VoiceCatalog::from_manifest(&manifest()?, &self.models_dir);
        let started = Voices::start(
            catalog,
            &SherpaSettings {
                threads: VOICE_THREADS,
            },
            voices,
        )?;
        if started.switch.selected().is_empty() {
            let reasons: Vec<String> = started
                .unavailable
                .iter()
                .map(|(lang, error)| format!("{lang:?}: {error}"))
                .collect();
            return Err(VoiceStartError::NoVoice(if reasons.is_empty() {
                "no voice in models.lock".to_owned()
            } else {
                reasons.join("; ")
            }));
        }
        Ok(SpeechParts {
            engine: Box::new(started.voices),
            output: Box::new(SystemOutput::open()?),
            switch: Some(started.switch),
        })
    }

    fn listening(&self) -> Result<ListeningParts, VoiceStartError> {
        let model = manifest()?
            .model(VAD_MODEL)
            .map_err(|error| VoiceStartError::Manifest(error.to_string()))?
            .dir_in(&self.models_dir)
            .join(VAD_FILE);
        Ok(ListeningParts {
            audio: Arc::new(SystemAudio),
            vad: Box::new(SileroVad::open(&model, &vad_settings())?),
            transcriber: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_detector_model_is_in_the_manifest() {
        let manifest = manifest().unwrap();
        let model = manifest.model(VAD_MODEL).unwrap();
        assert!(model.files.iter().any(|file| file.name == VAD_FILE));
    }

    #[test]
    fn models_not_installed_fail_the_start_and_say_so() {
        let empty = tempfile::tempdir().unwrap();
        let voice = SystemVoice::new(empty.path());
        let speech = voice.speech(&BTreeMap::new()).unwrap_err();
        assert!(matches!(speech, VoiceStartError::NoVoice(_)), "{speech}");
        let listening = voice.listening().unwrap_err();
        assert!(matches!(listening, VoiceStartError::Vad(_)), "{listening}");
    }

    #[test]
    fn the_detector_settings_are_valid() {
        vad_settings().check().unwrap();
    }
}
