//! The real parts of the voice chain: the voices and the speech detector
//! of `models.lock`, installed under the models folder (`<data>/models/` or
//! the chosen one, ADR-0128), the system's
//! loudspeaker and microphones, or other devices (a file, for the end-to-end
//! test of the whole chain on a machine without sound).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use jarvis_protocol::{Lang, RecognitionModel, VoiceInfo, VoiceModels, VoiceModelsError};

use super::config::vad_settings;
use super::ports::{ListeningParts, SpeechParts, VoiceParts, VoiceStartError};
use crate::capture::{AudioBackend, SystemAudio};
use crate::clock::{Clock, SystemClock};
use crate::priority::SystemPriority;
use crate::silero::SileroVad;
use crate::stt::{SecondPass, StreamingTransducer, SttEngine, TwoPass};
use crate::tts::{AudioOutput, OutputError, SystemOutput, VoiceCatalog, VoiceSetupError, Voices};

/// Opens the loudspeaker, once per start of the speech chain.
pub type OpenOutput = Arc<dyn Fn() -> Result<Box<dyn AudioOutput>, OutputError> + Send + Sync>;

/// The system's voice chain, on the models installed in `models_dir`.
#[derive(Clone)]
pub struct SystemVoice {
    models_dir: PathBuf,
    models: Arc<dyn VoiceModels>,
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
    /// The voice chain on the models of `models_dir` (the models folder)
    /// resolved through `models`, the system's microphones and default
    /// loudspeaker.
    #[must_use]
    pub fn new(models_dir: impl Into<PathBuf>, models: Arc<dyn VoiceModels>) -> Self {
        let output_clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
        Self {
            models_dir: models_dir.into(),
            models,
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

fn map_models_error(error: VoiceModelsError) -> VoiceStartError {
    match error {
        VoiceModelsError::Io { path, reason } => {
            VoiceStartError::Voices(VoiceSetupError::ReadFolder { path, reason })
        }
        other => VoiceStartError::Manifest(other.to_string()),
    }
}

impl VoiceParts for SystemVoice {
    fn speech(&self, voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        let catalog = VoiceCatalog::from_specs(self.models.voices().map_err(map_models_error)?);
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

    fn listening(&self, recognition: RecognitionModel) -> Result<ListeningParts, VoiceStartError> {
        let model = self.models.vad_file().map_err(map_models_error)?;
        let recognition = installed_recognition(&*self.models, recognition);
        let second_dir = self.models_dir.join(recognition.model_id());
        let models_dir = self.models_dir.clone();
        Ok(ListeningParts {
            audio: Arc::clone(&self.audio),
            vad: Box::new(SileroVad::open(&model, &vad_settings())?),
            // Nemotron (ADR-0034), loaded on the listening thread, which it
            // raises (ADR-0035); it also hears Jarvis's name at rest
            // (ADR-0080). A model not
            // installed leaves the requests typed and only the shortcut
            // wakes Jarvis, with a warning. The medium and heavy models add
            // their second pass (ADR-0100).
            recognizer: Some(Box::new(move || {
                let stream = StreamingTransducer::load(&models_dir, &SystemPriority)?;
                Ok(match SecondPass::load(&second_dir, recognition)? {
                    Some(second) => Box::new(TwoPass::new(stream, second)) as Box<dyn SttEngine>,
                    None => Box::new(stream),
                })
            })),
            recognition,
        })
    }

    fn microphones(&self) -> Option<Arc<dyn AudioBackend>> {
        Some(Arc::clone(&self.audio))
    }

    fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceStartError> {
        self.models
            .voices()
            .map_err(map_models_error)?
            .into_iter()
            .map(|voice| {
                let installed = self
                    .models
                    .voice_installed(&voice.id)
                    .map_err(map_models_error)?;
                Ok(VoiceInfo {
                    id: voice.id,
                    lang: voice.lang,
                    name: voice.name,
                    installed,
                })
            })
            .collect()
    }
}

/// `chosen` when its model is installed, otherwise the light model, which
/// the listening models always hold: Jarvis keeps hearing while a heavier
/// model downloads.
fn installed_recognition(models: &dyn VoiceModels, chosen: RecognitionModel) -> RecognitionModel {
    if models.recognition_installed(chosen) {
        chosen
    } else {
        RecognitionModel::Light
    }
}

#[cfg(test)]
mod tests {
    use jarvis_models::{Manifest, ManifestVoiceModels};

    use super::{
        Arc, BTreeMap, Lang, RecognitionModel, SystemVoice, VoiceModels, VoiceParts,
        VoiceStartError, installed_recognition,
    };

    fn bundled_voice(dir: &std::path::Path) -> SystemVoice {
        SystemVoice::new(dir, Arc::new(ManifestVoiceModels::bundled(dir)))
    }

    #[test]
    fn the_detector_model_is_in_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let vad = ManifestVoiceModels::bundled(dir.path()).vad_file().unwrap();
        assert_eq!(
            vad.file_name().and_then(|n| n.to_str()),
            Some("silero_vad.onnx")
        );
    }

    #[test]
    fn models_not_installed_fail_the_start_and_say_so() {
        let empty = tempfile::tempdir().unwrap();
        let voice = bundled_voice(empty.path());
        let speech = voice.speech(&BTreeMap::new()).unwrap_err();
        assert!(matches!(speech, VoiceStartError::NoVoice(_)), "{speech}");
        let listening = voice.listening(RecognitionModel::Light).unwrap_err();
        assert!(matches!(listening, VoiceStartError::Vad(_)), "{listening}");
    }

    #[test]
    fn a_voice_choice_the_manifest_does_not_list_starts_the_default_voice() {
        // Nothing installed: the start fails for want of the default French
        // voice's files, as with no choice, never on the choice itself.
        let empty = tempfile::tempdir().unwrap();
        let voice = bundled_voice(empty.path());
        let choices = BTreeMap::from([(Lang::Fr, "an-unlisted-voice".to_owned())]);
        let speech = voice.speech(&choices).unwrap_err();
        assert!(
            matches!(&speech, VoiceStartError::NoVoice(reason) if reason.contains("pocket-tts-fr-estelle")),
            "{speech}"
        );
    }

    #[test]
    fn a_chosen_model_not_installed_yet_leaves_the_light_one_hearing() {
        let models = tempfile::tempdir().unwrap();
        // The heavy model's id with one small file: its archive stays out
        // of the test's folder.
        let manifest = Manifest::from_toml(&format!(
            r#"
            version = 1
            [[models]]
            id = "{}"
            description = "the heavy recognition model's second pass"
            license = "CC-BY-4.0"
            homepage = "https://example.com"
            app = "listening"
            [[models.files]]
            name = "tokens.txt"
            url = "https://example.com/tokens.txt"
            size = 3
            sha256 = "{}1"
            "#,
            RecognitionModel::Heavy.model_id(),
            "0".repeat(63),
        ))
        .unwrap();
        let port = ManifestVoiceModels::with_manifest(models.path(), manifest.clone());
        for chosen in RecognitionModel::ALL {
            assert_eq!(
                installed_recognition(&port, chosen),
                RecognitionModel::Light,
                "{chosen:?}"
            );
        }
        let heavy = manifest.model(RecognitionModel::Heavy.model_id()).unwrap();
        let dir = heavy.dir_in(models.path());
        std::fs::create_dir_all(&dir).unwrap();
        for file in &heavy.files {
            std::fs::write(dir.join(&file.name), b"abc").unwrap();
            std::fs::write(
                dir.join(format!(".{}.sha256", file.name)),
                file.sha256.to_string(),
            )
            .unwrap();
        }
        assert_eq!(
            installed_recognition(&port, RecognitionModel::Heavy),
            RecognitionModel::Heavy
        );
    }

    #[test]
    fn the_voices_are_the_manifests_with_the_ones_installed() {
        // Read from models.lock, never a list in code; a voice is installed
        // once each of its files is there with its size and the record of
        // its checked SHA-256.
        let models = tempfile::tempdir().unwrap();
        let voice = bundled_voice(models.path());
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
                    "pocket-tts-fr-anna".to_owned(),
                    Lang::Fr,
                    "Anna".to_owned(),
                    false,
                ),
                (
                    "pocket-tts-fr-marius".to_owned(),
                    Lang::Fr,
                    "Marius".to_owned(),
                    false,
                ),
                (
                    "pocket-tts-fr-charles".to_owned(),
                    Lang::Fr,
                    "Charles".to_owned(),
                    false,
                ),
                (
                    "pocket-tts-en-azelma".to_owned(),
                    Lang::En,
                    "Azelma".to_owned(),
                    false,
                ),
                (
                    "pocket-tts-en-eve".to_owned(),
                    Lang::En,
                    "Eve".to_owned(),
                    false,
                ),
                (
                    "pocket-tts-en-charles".to_owned(),
                    Lang::En,
                    "Charles".to_owned(),
                    false,
                ),
                (
                    "pocket-tts-en-marius".to_owned(),
                    Lang::En,
                    "Marius".to_owned(),
                    false,
                ),
            ]
        };
        assert_eq!(listed(&voice), expected(false));
        let manifest = Manifest::bundled().unwrap();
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
