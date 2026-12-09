//! The real parts of the voice chain: the voices and the speech detector
//! of `models.lock`, installed under `<data>/models/`, the system's
//! loudspeaker and microphones, or other devices (a file, for the recette
//! of the whole chain on a machine without sound, JAR-139).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use jarvis_models::{Manifest, ModelsError};
use jarvis_protocol::{Lang, VoiceInfo};

use super::config::vad_settings;
use super::ports::{ListeningParts, SpeechParts, VoiceParts, VoiceStartError, WakeWord};
use crate::capture::{AudioBackend, SystemAudio};
use crate::clock::{Clock, SystemClock};
use crate::priority::SystemPriority;
use crate::silero::SileroVad;
use crate::stt::{StreamingTransducer, SttEngine};
use crate::tts::{
    AudioOutput, OutputError, SherpaSettings, SystemOutput, VoiceCatalog, VoiceSetupError, Voices,
};
#[cfg(test)]
use crate::wake::WakeSensitivity;
use crate::wake::{OpenWakeWord, SharedSensitivity, WakeListener, WakeWordFiles};

/// Inference threads of each voice (ADR-0032).
const VOICE_THREADS: u32 = 2;

/// The speech detection model (ADR-0033) and its file.
const VAD_MODEL: &str = "silero-vad-v6";
const VAD_FILE: &str = "silero_vad.onnx";

/// Opens the loudspeaker, once per start of the speech chain.
pub type OpenOutput = Arc<dyn Fn() -> Result<Box<dyn AudioOutput>, OutputError> + Send + Sync>;

/// The system's voice chain, on the models installed in `models_dir`.
#[derive(Clone)]
pub struct SystemVoice {
    models_dir: PathBuf,
    /// Where the user's wake word verifier may be (JAR-130).
    wakeword_dir: Option<PathBuf>,
    /// Where the app's resources are, when not the executable's folder: the
    /// bundled ONNX Runtime is there (JAR-178).
    runtime_dir: Option<PathBuf>,
    audio: Arc<dyn AudioBackend>,
    output: OpenOutput,
}

impl std::fmt::Debug for SystemVoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemVoice")
            .field("models_dir", &self.models_dir)
            .field("wakeword_dir", &self.wakeword_dir)
            .field("runtime_dir", &self.runtime_dir)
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
            wakeword_dir: None,
            runtime_dir: None,
            audio: Arc::new(SystemAudio),
            output: Arc::new(move || {
                SystemOutput::open(Arc::clone(&output_clock))
                    .map(|output| Box::new(output) as Box<dyn AudioOutput>)
            }),
        }
    }

    /// Looks for the user's wake word verifier,
    /// [`WAKE_VERIFIER_FILE`](crate::WAKE_VERIFIER_FILE), in `folder`
    /// (`<data>/wakeword/`): when it is there, it judges after the
    /// classifier; when it is not, the classifier runs alone.
    #[must_use]
    pub fn with_wakeword_dir(self, folder: impl Into<PathBuf>) -> Self {
        Self {
            wakeword_dir: Some(folder.into()),
            ..self
        }
    }

    /// Looks for the bundled ONNX Runtime in `folder`, the application's
    /// resources directory, as well as beside the executable (JAR-178).
    #[must_use]
    pub fn with_runtime_dir(self, folder: impl Into<PathBuf>) -> Self {
        Self {
            runtime_dir: Some(folder.into()),
            ..self
        }
    }

    fn wake_files(&self) -> WakeWordFiles {
        WakeWordFiles::in_models(&self.models_dir).with_verifier_in(self.wakeword_dir.as_deref())
    }

    /// The same models on other devices: `audio` for the microphones and
    /// `output` for the loudspeaker. The recette of the whole chain plays a
    /// file into a fake microphone and records the voice (JAR-139).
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
            output: (self.output)()?,
            switch: Some(started.switch),
        })
    }

    fn listening(&self, sensitivity: SharedSensitivity) -> Result<ListeningParts, VoiceStartError> {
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
            // raises (ADR-0035). A model not installed leaves the requests
            // typed, with a warning.
            recognizer: Some(Box::new(move || {
                StreamingTransducer::load(&models_dir, &SystemPriority)
                    .map(|engine| Box::new(engine) as Box<dyn SttEngine>)
            })),
            // openWakeWord (JAR-94), with the verifier if there is one
            // (JAR-130): without its models, the shortcut still wakes Jarvis.
            // The bundled ONNX Runtime may be in the resources folder
            // (JAR-178); an old one is refused with its version named.
            wake: OpenWakeWord::open_with_runtime_dir(
                &self.wake_files(),
                self.runtime_dir.as_deref(),
            )
            .inspect_err(|error| tracing::warn!(%error, "no wake word"))
            .ok()
            .map(|model| Box::new(WakeListener::new(model, sensitivity)) as Box<dyn WakeWord>),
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
        let listening = voice
            .listening(SharedSensitivity::new(WakeSensitivity::default()))
            .unwrap_err();
        assert!(matches!(listening, VoiceStartError::Vad(_)), "{listening}");
    }

    #[test]
    fn the_voices_are_the_manifests_with_the_ones_installed() {
        // JAR-171: read from models.lock, never a list in code; a voice is
        // installed once each of its files is there with its size and the
        // record of its checked SHA-256 (JAR-37's rule).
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
                (
                    "vits-coqui-fr-css10".to_owned(),
                    Lang::Fr,
                    "Coqui CSS10".to_owned(),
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

    #[test]
    fn the_verifier_is_looked_for_in_the_wakeword_folder() {
        let voice = SystemVoice::new("data/models");
        assert_eq!(voice.wake_files().verifier, None);
        let voice = voice.with_wakeword_dir("data/wakeword");
        assert_eq!(
            voice.wake_files().verifier.as_deref(),
            Some(std::path::Path::new("data/wakeword/jarvis-verifier.onnx"))
        );
    }
}
