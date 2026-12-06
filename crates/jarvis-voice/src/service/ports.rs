//! What the voice service opens at start: the parts of the speech chain and
//! of the listening chain. [`SystemVoice`](crate::SystemVoice) opens the real
//! ones; tests give fakes, a voice that fails to start included.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{Lang, VoiceHealth};

use crate::capture::{AudioBackend, CaptureError};
use crate::silero::VadError;
use crate::stt::SttError;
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

    /// The listening chain: the microphones, the speech detector and, once
    /// it exists, the recognizer.
    ///
    /// # Errors
    ///
    /// A [`VoiceStartError`] when the speech detector cannot load.
    fn listening(&self) -> Result<ListeningParts, VoiceStartError>;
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
    /// Turns an utterance into text, `voice.final`. `None` until the
    /// recognizer is wired (JAR-96): an utterance is then only detected
    /// (`voice.speech_start`), never answered.
    pub transcriber: Option<Box<dyn Transcriber>>,
}

impl std::fmt::Debug for ListeningParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListeningParts")
            .field("transcriber", &self.transcriber.is_some())
            .finish_non_exhaustive()
    }
}

/// What was said in an utterance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeardText {
    /// The transcript.
    pub text: String,
    /// The language it was said in.
    pub lang: Lang,
}

/// Speech recognition of a whole utterance: the entry point of the
/// recognizer (JAR-96). Runs on the listening thread.
pub trait Transcriber: Send {
    /// Transcribes `utterance`, 16 kHz mono; `None` when nothing was
    /// understood.
    ///
    /// # Errors
    ///
    /// An [`SttError`] when the recognizer fails.
    fn transcribe(&mut self, utterance: &[f32]) -> Result<Option<HeardText>, SttError>;
}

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
    use super::*;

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
