//! The voice events' way to the core.

use jarvis_protocol::VoiceEvent;
use tokio::sync::mpsc::UnboundedSender;

/// Sends `event` to the core; once the core no longer listens (Jarvis is
/// closing), the event is dropped.
pub(super) fn send(events: &UnboundedSender<VoiceEvent>, event: VoiceEvent) {
    if events.send(event).is_err() {
        tracing::debug!("voice event dropped: the core no longer listens");
    }
}
