//! [`MemoryBank`]: the long-term memory in `jarvis.db`, behind the
//! protocol's [`MemoryStore`] port, for the core's `Memory`
//! (EF-29).

use std::path::Path;

use jarvis_protocol::{
    MemoryCursor, MemoryId, MemoryItem, MemoryPage, MemoryRewrite, MemoryStore, PageSize,
    StoreError,
};
use parking_lot::Mutex;

use crate::database::Database;
use crate::error::Result;

/// The memory items of one `jarvis.db`.
///
/// Its own connection, beside the history's: SQLite in WAL mode lets a
/// reader run beside the writer, and each waits 5 s for the other's write
/// lock. Every call blocks on SQLite: an async caller runs it on a blocking
/// thread.
#[derive(Debug)]
pub struct MemoryBank {
    db: Mutex<Database>,
}

impl MemoryBank {
    /// The memory of the database at `path`, created or brought up to date
    /// as [`Database::open`] does.
    ///
    /// # Errors
    ///
    /// Same as [`Database::open`].
    pub fn open(path: &Path) -> Result<Self> {
        Database::open(path).map(Self::new)
    }

    /// The memory of `db`.
    #[must_use]
    pub fn new(db: Database) -> Self {
        Self { db: Mutex::new(db) }
    }
}

impl MemoryStore for MemoryBank {
    fn remember(&self, items: &[MemoryItem]) -> std::result::Result<(), StoreError> {
        self.db
            .lock()
            .remember(items)
            .map_err(|err| StoreError::Write(err.to_string()))
    }

    fn recall(&self, query: &str, k: usize) -> std::result::Result<Vec<MemoryItem>, StoreError> {
        self.db
            .lock()
            .recall(query, k)
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn list(
        &self,
        after: Option<&MemoryCursor>,
        limit: PageSize,
    ) -> std::result::Result<MemoryPage, StoreError> {
        self.db
            .lock()
            .list_memory(after, limit)
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn item(&self, id: &MemoryId) -> std::result::Result<Option<MemoryItem>, StoreError> {
        self.db
            .lock()
            .memory_item(id)
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn update(
        &self,
        id: &MemoryId,
        content: &str,
    ) -> std::result::Result<MemoryRewrite, StoreError> {
        self.db
            .lock()
            .update_memory(id, content)
            .map_err(|err| StoreError::Write(err.to_string()))
    }

    fn forget(&self, id: &MemoryId) -> std::result::Result<bool, StoreError> {
        self.db
            .lock()
            .forget(id)
            .map_err(|err| StoreError::Write(err.to_string()))
    }

    fn clear(&self) -> std::result::Result<(), StoreError> {
        self.db
            .lock()
            .clear_memory()
            .map_err(|err| StoreError::Write(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::{MemoryBank, MemoryId, MemoryItem, MemoryStore, PageSize};
    use jarvis_protocol::{MemoryKind, SessionId};

    #[test]
    fn keeps_recalls_and_erases_through_the_port() {
        let temp = tempfile::tempdir().unwrap();
        let store: &dyn MemoryStore = &MemoryBank::open(&temp.path().join("jarvis.db")).unwrap();
        let item = MemoryItem {
            id: MemoryId::new("m1"),
            kind: MemoryKind::Request,
            content: "mets du jazz".into(),
            task: None,
            source_session: Some(SessionId::new("never recorded")),
            created_at_ms: jarvis_protocol::Timestamp::new(1_000),
        };
        store.remember(std::slice::from_ref(&item)).unwrap();
        let kept = MemoryItem {
            source_session: None,
            ..item
        };
        assert_eq!(
            store.recall("du jazz", 4).unwrap(),
            std::slice::from_ref(&kept)
        );
        let page = store.list(None, PageSize::new(10).unwrap()).unwrap();
        assert_eq!((page.items, page.total), (vec![kept], 1));
        assert!(store.forget(&MemoryId::new("m1")).unwrap());
        store.clear().unwrap();
        assert_eq!(
            store.list(None, PageSize::new(10).unwrap()).unwrap().total,
            0
        );
    }
}
