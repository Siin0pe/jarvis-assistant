//! The stores of `jarvis.db`, opened and migrated before the core is wired
//! (JAR-9, JAR-10).

use std::sync::Arc;

use anyhow::Context as _;
use jarvis_core::{Memory, SessionManager};
use jarvis_storage::{DataDir, HistoryStore, MemoryBank};

/// The stores of `jarvis.db`, created or migrated now: the conversations,
/// read back after a restart (JAR-9), and the long-term memory, on its own
/// connection, kept at each close and recalled at each turn (JAR-10).
pub(super) fn open_database(data: &DataDir) -> anyhow::Result<(Arc<SessionManager>, Arc<Memory>)> {
    let database_file = data.database_file();
    let history = HistoryStore::open(&database_file)
        .with_context(|| format!("history database: cannot open {}", database_file.display()))?;
    let memory_bank = MemoryBank::open(&database_file)
        .with_context(|| format!("memory database: cannot open {}", database_file.display()))?;
    Ok((
        Arc::new(SessionManager::new(Arc::new(history))),
        Arc::new(Memory::new(Arc::new(memory_bank))),
    ))
}
