//! The updates of Jarvis, plugged into the core's ports (JAR-36).

use std::sync::Arc;

use jarvis_core::{EventBus, Memory, Orchestrator, SessionManager, UpdateManager, UpdatePorts};
use jarvis_protocol::{UpdateNotes, Updater};
use jarvis_storage::DataDir;

use crate::clock::SystemClock;

/// The updates of Jarvis: checked every 6 hours while `autoUpdateCheck` is
/// on, and installed between two turns, after the sessions, the memory and
/// the settings are written (JAR-36). Built before `Jarvis` takes the services
/// it borrows.
pub(super) fn update_manager(
    data: &DataDir,
    bus: &EventBus,
    updater: Arc<dyn Updater>,
    orchestrator: &Arc<Orchestrator>,
    sessions: &Arc<SessionManager>,
    memory: &Arc<Memory>,
) -> UpdateManager {
    let (flush_orchestrator, flush_sessions, flush_memory) = (
        Arc::clone(orchestrator),
        Arc::clone(sessions),
        Arc::clone(memory),
    );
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
                let (orchestrator, sessions, memory) = (
                    Arc::clone(&flush_orchestrator),
                    Arc::clone(&flush_sessions),
                    Arc::clone(&flush_memory),
                );
                Box::pin(async move {
                    // The history's writes, then the memory's, which waits
                    // for them: as at the end of Jarvis.
                    tokio::join!(
                        sessions.flush(),
                        memory.flush(),
                        orchestrator.flush_settings()
                    );
                })
            }),
        },
    )
}
