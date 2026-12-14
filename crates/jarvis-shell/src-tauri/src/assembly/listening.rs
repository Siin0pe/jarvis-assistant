//! What the voice is told once its listening models are installed.

use std::sync::Arc;

use jarvis_core::ListeningReady;
use jarvis_voice::VoiceServiceClient;

/// The voice told that its listening models are installed: it opens
/// the listening it could not start without them, or loads the recognition
/// model chosen, so Jarvis hears his name without a restart (ADR-0080,
/// ADR-0100).
pub(super) struct VoiceListening(pub(super) Arc<VoiceServiceClient>);

impl ListeningReady for VoiceListening {
    fn ready(&self) {
        self.0.listening_installed();
    }
}
