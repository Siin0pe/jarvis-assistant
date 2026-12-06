//! What the engine needs to load a voice: a loader and the model it gives,
//! sherpa-onnx's in production and fakes in tests.

use crate::tts::ports::{Speech, TtsError};
use crate::tts::voices::{CatalogVoice, VoiceSetupError};

/// A loaded voice: the model of one [`CatalogVoice`].
pub(crate) trait VoiceModel: Send + Sync {
    /// Synthesizes one sentence. Blocking.
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError>;
}

/// Loads a voice's model. Blocking: a model takes up to seconds.
pub(crate) trait VoiceLoader: Send + Sync {
    /// Loads `voice`.
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError>;
}
