//! The voice link while Jarvis has no voice chain (JAR-12 to JAR-16): the
//! answers are not spoken and nothing is heard. It says so instead of
//! pretending: speaking or changing the microphone mode is an error.

use async_trait::async_trait;
use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceLevels,
    VoiceLink, VoiceMode,
};
use tokio::sync::{mpsc, watch};

/// Why a voice request fails.
const NO_VOICE: &str = "no voice chain in this version of Jarvis";

/// A [`VoiceLink`] with no microphone and no speech.
#[derive(Debug)]
pub(crate) struct NoVoice {
    /// Silence, the only level there is.
    levels: watch::Sender<VoiceLevels>,
}

impl NoVoice {
    pub(crate) fn new() -> Self {
        Self {
            levels: watch::Sender::new(VoiceLevels {
                input: 0,
                output: 0,
            }),
        }
    }
}

#[async_trait]
impl VoiceLink for NoVoice {
    async fn speak(&self, _text: String, _turn_id: TurnId, _lang: Lang) -> Result<(), VoiceError> {
        Err(VoiceError::Device(NO_VOICE.to_owned()))
    }

    async fn end_turn(&self, _turn_id: TurnId) {}

    async fn stop(&self) {}

    async fn set_mode(&self, _mode: VoiceMode) -> Result<(), VoiceError> {
        Err(VoiceError::Device(NO_VOICE.to_owned()))
    }

    async fn set_listen_state(&self, _state: ListenState) {}

    async fn push_to_talk(&self, _pressed: bool) {}

    /// Nothing to configure: the voice settings stay in `config.toml` for
    /// the voice chain to come.
    async fn configure(&self, _settings: &CoreSettings) -> Result<(), VoiceError> {
        Ok(())
    }

    async fn input_devices(&self) -> Vec<AudioDevice> {
        Vec::new()
    }

    async fn report_levels(&self, _enabled: bool) {}

    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.levels.subscribe()
    }

    /// No events: the orchestrator then starts no voice listener.
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refuses_to_speak_and_hears_nothing() {
        let voice = NoVoice::new();
        let spoken = voice
            .speak("Bonjour.".to_owned(), TurnId::new("t"), Lang::Fr)
            .await;
        assert!(matches!(spoken, Err(VoiceError::Device(_))), "{spoken:?}");
        assert!(voice.set_mode(VoiceMode::Ptt).await.is_err());
        assert!(voice.take_events().is_none());
        assert_eq!(voice.input_devices().await, Vec::<AudioDevice>::new());
        assert_eq!(
            *voice.levels().borrow(),
            VoiceLevels {
                input: 0,
                output: 0
            }
        );
    }
}
