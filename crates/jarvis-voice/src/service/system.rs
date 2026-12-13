//! The real parts of the voice chain: the voices and the speech detector
//! of `models.lock`, installed under `<data>/models/`, the system's
//! loudspeaker and microphones, or other devices (a file, for the end-to-end
//! test of the whole chain on a machine without sound).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use jarvis_models::{Manifest, ModelsError};
use jarvis_protocol::{Lang, VoiceInfo};

use super::config::vad_settings;
use super::ports::{ListeningParts, SpeechParts, VoiceParts, VoiceStartError};
use crate::capture::{AudioBackend, SystemAudio};
use crate::clock::{Clock, SystemClock};
use crate::priority::SystemPriority;
use crate::silero::SileroVad;
use crate::stt::{StreamingTransducer, SttEngine};
use crate::tts::{AudioOutput, OutputError, SystemOutput, VoiceCatalog, VoiceSetupError, Voices};

/// The speech detection model (ADR-0033) and its file.
const VAD_MODEL: &str = "silero-vad-v6";
const VAD_FILE: &str = "silero_vad.onnx";

/// Opens the loudspeaker, once per start of the speech chain.
pub type OpenOutput = Arc<dyn Fn() -> Result<Box<dyn AudioOutput>, OutputError> + Send + Sync>;

/// The system's voice chain, on the models installed in `models_dir`.
#[derive(Clone)]
pub struct SystemVoice {
    models_dir: PathBuf,
    audio: Arc<dyn AudioBackend>,
    output: OpenOutput,
}

impl std::fmt::Debug for SystemVoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemVoice")
            .field("models_dir", &self.models_dir)
            .finish_non_exhaustive()
    }
}

impl SystemVoice {
    /// The voice chain on the models of `models_dir` (`<data>/models/`),
    /// the system's microphones and default loudspeaker.
    #[must_use]
    pub fn new(models_dir: impl Into<PathBuf>) -> Self {
        let output_clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
        Self {
            models_dir: models_dir.into(),
            audio: Arc::new(SystemAudio),
            output: Arc::new(move || {
                SystemOutput::open(Arc::clone(&output_clock))
                    .map(|output| Box::new(output) as Box<dyn AudioOutput>)
            }),
        }
    }

    /// The same models on other devices: `audio` for the microphones and
    /// `output` for the loudspeaker. The end-to-end test of the whole chain
    /// plays a file into a fake microphone and records the voice.
    #[must_use]
    pub fn with_devices(mut self, audio: Arc<dyn AudioBackend>, output: OpenOutput) -> Self {
        self.audio = audio;
        self.output = output;
        self
    }
}

fn manifest() -> Result<Manifest, VoiceStartError> {
    Manifest::bundled().map_err(|error| VoiceStartError::Manifest(error.to_string()))
}

impl VoiceParts for SystemVoice {
    fn speech(&self, voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        let catalog = VoiceCatalog::from_manifest(&manifest()?, &self.models_dir);
        let started = Voices::start(catalog, voices)?;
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
            output: (self.output)()?,
            switch: Some(started.switch),
        })
    }

    fn listening(&self) -> Result<ListeningParts, VoiceStartError> {
        let model = manifest()?
            .model(VAD_MODEL)
            .map_err(|error| VoiceStartError::Manifest(error.to_string()))?
            .dir_in(&self.models_dir)
            .join(VAD_FILE);
        let models_dir = self.models_dir.clone();
        Ok(ListeningParts {
            audio: Arc::clone(&self.audio),
            vad: Box::new(SileroVad::open(&model, &vad_settings())?),
            // Nemotron (ADR-0034), loaded on the listening thread, which it
            // raises (ADR-0035); it also hears Jarvis's name at rest
            // (ADR-0080). A model not
            // installed leaves the requests typed and only the shortcut
            // wakes Jarvis, with a warning.
            recognizer: Some(Box::new(move || {
                StreamingTransducer::load(&models_dir, &SystemPriority)
                    .map(|engine| Box::new(engine) as Box<dyn SttEngine>)
            })),
        })
    }

    fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceStartError> {
        manifest()?
            .voices()
            .map(|(model, voice)| {
                let installed = jarvis_models::installed(&self.models_dir, model).map_err(
                    |error| match error {
                        ModelsError::Io { path, source } => {
                            VoiceStartError::Voices(VoiceSetupError::ReadFolder {
                                path,
                                reason: source.to_string(),
                            })
                        }
                        other => VoiceStartError::Manifest(other.to_string()),
                    },
                )?;
                Ok(VoiceInfo {
                    id: model.id.clone(),
                    lang: voice.lang,
                    name: voice.name.clone(),
                    installed,
                })
            })
            .collect()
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
    fn a_voice_choice_the_manifest_does_not_list_starts_the_default_voice() {
        // Nothing installed: the start fails for want of the default French
        // voice's files, as with no choice, never on the choice itself.
        let empty = tempfile::tempdir().unwrap();
        let voice = SystemVoice::new(empty.path());
        let choices = BTreeMap::from([(Lang::Fr, "an-unlisted-voice".to_owned())]);
        let speech = voice.speech(&choices).unwrap_err();
        assert!(
            matches!(&speech, VoiceStartError::NoVoice(reason) if reason.contains("pocket-tts-fr-estelle")),
            "{speech}"
        );
    }

    #[test]
    fn the_voices_are_the_manifests_with_the_ones_installed() {
        // Read from models.lock, never a list in code; a voice is installed
        // once each of its files is there with its size and the record of
        // its checked SHA-256.
        let models = tempfile::tempdir().unwrap();
        let voice = SystemVoice::new(models.path());
        let listed = |voice: &SystemVoice| -> Vec<(String, Lang, String, bool)> {
            voice
                .voices()
                .unwrap()
                .into_iter()
                .map(|voice| (voice.id, voice.lang, voice.name, voice.installed))
                .collect()
        };
        let expected = |estelle| {
            vec![
                (
                    "pocket-tts-fr-estelle".to_owned(),
                    Lang::Fr,
                    "Estelle".to_owned(),
                    estelle,
                ),
                (
                    "pocket-tts-en-azelma".to_owned(),
                    Lang::En,
                    "Azelma".to_owned(),
                    false,
                ),
            ]
        };
        assert_eq!(listed(&voice), expected(false));
        let manifest = manifest().unwrap();
        let estelle = manifest.model("pocket-tts-fr-estelle").unwrap();
        let dir = estelle.dir_in(models.path());
        std::fs::create_dir_all(&dir).unwrap();
        for file in &estelle.files {
            // Sparse: the size counts, not the bytes.
            std::fs::File::create(dir.join(&file.name))
                .unwrap()
                .set_len(file.size)
                .unwrap();
        }
        assert_eq!(listed(&voice), expected(false), "no record of a check");
        for file in &estelle.files {
            std::fs::write(
                dir.join(format!(".{}.sha256", file.name)),
                file.sha256.to_string(),
            )
            .unwrap();
        }
        assert_eq!(listed(&voice), expected(true));
    }
}
