//! What the voice service opens at start: the parts of the speech chain and
//! of the listening chain. [`SystemVoice`](crate::SystemVoice) opens the real
//! ones; tests give fakes, a voice that fails to start included.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{Lang, RecognitionModel, VoiceHealth, VoiceInfo};

use crate::capture::{AudioBackend, CaptureError};
use crate::silero::VadError;
use crate::stt::{SttEngine, SttError};
use crate::tts::{AudioOutput, OutputError, TtsEngine, VoiceSetupError, VoiceSwitch};
use crate::vad::Vad;

/// Opens the parts of the voice chain. Both calls block (models load and
/// warm up): the service makes them on a blocking thread.
pub trait VoiceParts: Send + Sync {
    /// The speech chain: the voices chosen in `voices`
    /// (`CoreSettings::voices`) and the loudspeaker.
    ///
    /// # Errors
    ///
    /// A [`VoiceStartError`] when no voice can speak or there is no output.
    fn speech(&self, voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError>;

    /// The listening chain: the microphones, the speech detector and the
    /// recognizer, which also hears Jarvis's name at rest (ADR-0080). The
    /// recognizer reads `recognition`, the model chosen in the settings,
    /// once it is installed, and the light model until then (ADR-0100).
    ///
    /// # Errors
    ///
    /// A [`VoiceStartError`] when the speech detector cannot load.
    fn listening(&self, recognition: RecognitionModel) -> Result<ListeningParts, VoiceStartError>;

    /// The voices that [`speech`](Self::speech) chooses from, in their
    /// order, each with whether its model is installed (`voice.list`).
    /// Blocking: it reads the models' folders.
    ///
    /// # Errors
    ///
    /// A [`VoiceStartError`] when the manifest or a model's folder cannot
    /// be read.
    fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceStartError>;

    /// The microphones, without any listening model: listed, and read for
    /// their level, before the listening chain can open. `None` for parts
    /// that reach a microphone only through [`listening`](Self::listening).
    fn microphones(&self) -> Option<Arc<dyn AudioBackend>> {
        None
    }
}

/// The speech chain, for the [`Speaker`](crate::Speaker).
pub struct SpeechParts {
    /// Text to speech.
    pub engine: Box<dyn TtsEngine>,
    /// Where speech is heard.
    pub output: Box<dyn AudioOutput>,
    /// Changes the voices at `configure`; `None` for an engine without a
    /// choice of voices.
    pub switch: Option<VoiceSwitch>,
}

impl std::fmt::Debug for SpeechParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpeechParts")
            .field("switch", &self.switch)
            .finish_non_exhaustive()
    }
}

/// The listening chain.
pub struct ListeningParts {
    /// The microphones.
    pub audio: Arc<dyn AudioBackend>,
    /// The speech detection model.
    pub vad: Box<dyn Vad>,
    /// Loads the speech recognizer, on the listening thread: its
    /// transcripts give `voice.wake` (Jarvis called by his name, ADR-0080),
    /// `voice.final` and the barge-in. `None` leaves an utterance only
    /// detected (`voice.speech_start`), never answered: only the shortcut
    /// wakes Jarvis.
    pub recognizer: Option<LoadRecognizer>,
    /// The recognition model `recognizer` loads: the one chosen, or the
    /// light one while the chosen one is not installed.
    pub recognition: RecognitionModel,
}

impl std::fmt::Debug for ListeningParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListeningParts")
            .field("recognizer", &self.recognizer.is_some())
            .field("recognition", &self.recognition)
            .finish_non_exhaustive()
    }
}

/// Loads the speech recognizer. Called once, first thing on the listening
/// thread: [`StreamingTransducer::load`](crate::StreamingTransducer::load)
/// raises the thread that calls it, so ONNX Runtime's threads inherit the
/// voice's priority (ADR-0034, ADR-0035).
pub type LoadRecognizer = Box<dyn FnOnce() -> Result<Box<dyn SttEngine>, SttError> + Send>;

/// Why a part of the voice chain did not start.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum VoiceStartError {
    /// No voice of any language could load: nothing could be spoken.
    #[error("no voice can speak: {0}")]
    NoVoice(String),
    /// A voice choice is refused or a setting is out of range.
    #[error("voices: {0}")]
    Voices(#[from] VoiceSetupError),
    /// The loudspeaker.
    #[error(transparent)]
    Output(#[from] OutputError),
    /// The microphone.
    #[error("microphone: {0}")]
    Capture(#[from] CaptureError),
    /// The speech detector.
    #[error("speech detection: {0}")]
    Vad(#[from] VadError),
    /// The model manifest.
    #[error("model manifest: {0}")]
    Manifest(String),
    /// A thread could not start.
    #[error("cannot start a voice thread: {0}")]
    Thread(String),
}

impl VoiceStartError {
    /// How `voice.health` shows it: a missing microphone is
    /// [`VoiceHealth::NoDevice`], typed requests still work; anything else
    /// is [`VoiceHealth::Failed`].
    #[must_use]
    pub fn health(&self) -> VoiceHealth {
        match self {
            Self::Capture(error) => error.health(),
            other => VoiceHealth::Failed {
                reason: other.to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptureError, VoiceHealth, VoiceStartError};

    #[test]
    fn a_missing_microphone_is_no_device_and_the_rest_a_failure() {
        assert_eq!(
            VoiceStartError::Capture(CaptureError::NoDevice).health(),
            VoiceHealth::NoDevice
        );
        assert!(matches!(
            VoiceStartError::NoVoice("not installed".to_owned()).health(),
            VoiceHealth::Failed { reason } if reason.contains("not installed")
        ));
    }
}
