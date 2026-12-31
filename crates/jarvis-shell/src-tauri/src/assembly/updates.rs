//! The updates of Jarvis, plugged into the core's ports.

use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator, SessionManager, UpdateManager, UpdatePorts};
use jarvis_protocol::{UpdateNotes, Updater};
use jarvis_storage::DataDir;

use crate::clock::SystemClock;

/// The updates of Jarvis: checked every 6 hours while `autoUpdateCheck` is
/// on, and installed between two turns, after the sessions and the settings
/// are written. Built before `Jarvis` takes the services
/// it borrows.
pub(super) fn update_manager(
    data: &DataDir,
    bus: &EventBus,
    updater: Arc<dyn Updater>,
    orchestrator: &Arc<Orchestrator>,
    sessions: &Arc<SessionManager>,
) -> UpdateManager {
    let (flush_orchestrator, flush_sessions) = (Arc::clone(orchestrator), Arc::clone(sessions));
    let (settings_orchestrator, channel_orchestrator) =
        (Arc::clone(orchestrator), Arc::clone(orchestrator));
    UpdateManager::new(
        bus.clone(),
        UpdatePorts {
            updater,
            notes: Arc::new(jarvis_storage::UpdateNotesFile::new(
                data.root().join(jarvis_storage::UPDATE_NOTES_FILE),
            )) as Arc<dyn UpdateNotes>,
            turns: Arc::clone(orchestrator) as _,
            clock: Arc::new(SystemClock),
            auto_check: Arc::new(move || settings_orchestrator.settings().auto_update_check),
            channel: Arc::new(move || channel_orchestrator.settings().update_channel),
            before_exit: Arc::new(move || {
                let (orchestrator, sessions) =
                    (Arc::clone(&flush_orchestrator), Arc::clone(&flush_sessions));
                Box::pin(async move {
                    // As at the end of Jarvis.
                    tokio::join!(sessions.flush(), orchestrator.flush_settings());
                })
            }),
        },
    )
}
