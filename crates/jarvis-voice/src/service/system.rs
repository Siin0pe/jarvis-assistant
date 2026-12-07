//! The real parts of the voice chain: the voices and the speech detector
//! of `models.lock`, installed under `<data>/models/`, the system's
//! loudspeaker and microphones, or other devices (a file, for the recette
//! of the whole chain on a machine without sound, JAR-139).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use jarvis_models::Manifest;
use jarvis_protocol::Lang;

use super::listening::vad_settings;
use super::ports::{ListeningParts, SpeechParts, VoiceParts, VoiceStartError, WakeWord};
use crate::capture::{AudioBackend, SystemAudio};
use crate::priority::SystemPriority;
use crate::silero::SileroVad;
use crate::stt::{StreamingTransducer, SttEngine};
use crate::tts::{AudioOutput, OutputError, SherpaSettings, SystemOutput, VoiceCatalog, Voices};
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
    audio: Arc<dyn AudioBackend>,
    output: OpenOutput,
}

impl std::fmt::Debug for SystemVoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemVoice")
            .field("models_dir", &self.models_dir)
            .field("wakeword_dir", &self.wakeword_dir)
            .finish_non_exhaustive()
    }
}

impl SystemVoice {
    /// The voice chain on the models of `models_dir` (`<data>/models/`),
    /// the system's microphones and default loudspeaker.
    #[must_use]
    pub fn new(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
            wakeword_dir: None,
            audio: Arc::new(SystemAudio),
            output: Arc::new(|| {
                SystemOutput::open().map(|output| Box::new(output) as Box<dyn AudioOutput>)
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
            wake: OpenWakeWord::open(&self.wake_files())
                .inspect_err(|error| tracing::warn!(%error, "no wake word"))
                .ok()
                .map(|model| Box::new(WakeListener::new(model, sensitivity)) as Box<dyn WakeWord>),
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
        let listening = voice
            .listening(SharedSensitivity::new(WakeSensitivity::default()))
            .unwrap_err();
        assert!(matches!(listening, VoiceStartError::Vad(_)), "{listening}");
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
