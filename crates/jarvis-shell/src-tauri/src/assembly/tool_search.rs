//! « Recherche des outils » (`CoreSettings::tool_search`, ADR-0236): its
//! server runs while the setting is on.

use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator};
use jarvis_model::LocalEmbedder;
use jarvis_protocol::Event;
use tokio::sync::broadcast::error::RecvError;

/// Switches `tool_search` as the settings say, now and at each
/// `settings.changed`. Returns at once; runs until the bus closes.
pub(super) fn follow(
    tool_search: Arc<LocalEmbedder>,
    bus: &EventBus,
    orchestrator: &Arc<Orchestrator>,
) {
    let mut events = bus.subscribe();
    let orchestrator = Arc::clone(orchestrator);
    tool_search.switch(orchestrator.settings().tool_search);
    tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok(envelope) => {
                    if let Event::SettingsChanged { settings } = envelope.event {
                        tool_search.switch(settings.tool_search);
                    }
                }
                Err(RecvError::Lagged(_)) => {
                    // The change may be among the events missed.
                    tool_search.switch(orchestrator.settings().tool_search);
                }
                Err(RecvError::Closed) => return,
            }
        }
    });
}
