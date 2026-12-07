//! What the engine needs to load a voice: a loader and the model it gives,
//! sherpa-onnx's and Pocket TTS's in production, fakes in tests.

use tokio_util::sync::CancellationToken;

use crate::tts::ports::{Speech, TtsError};
use crate::tts::voices::{CatalogVoice, VoiceSetupError};

/// A loaded voice: the model of one [`CatalogVoice`].
pub(crate) trait VoiceModel: Send + Sync {
    /// Synthesizes one sentence. Blocking.
    fn synthesize(&self, text: &str) -> Result<Speech, TtsError>;

    /// Synthesizes one sentence part by part, as
    /// [`TtsEngine::synthesize_parts`](crate::TtsEngine::synthesize_parts)
    /// does. Blocking. The default gives the whole sentence as one part.
    fn synthesize_parts(
        &self,
        text: &str,
        stop: &CancellationToken,
        part: &mut (dyn FnMut(Speech) -> bool + Send),
    ) -> Result<(), TtsError> {
        let speech = self.synthesize(text)?;
        if !stop.is_cancelled() {
            part(speech);
        }
        Ok(())
    }
}

/// Loads a voice's model. Blocking: a model takes up to seconds.
pub(crate) trait VoiceLoader: Send + Sync {
    /// Loads `voice`.
    fn load(&self, voice: &CatalogVoice) -> Result<Box<dyn VoiceModel>, VoiceSetupError>;
}
