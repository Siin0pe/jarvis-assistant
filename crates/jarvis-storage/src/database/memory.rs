//! Long-term memory items (EF-29).

use jarvis_protocol::{MemoryId, MemoryItem, MemoryKind, SessionId};
use rusqlite::params;

use super::Database;
use super::sql::{from_sql, to_sql};
use crate::error::Result;

impl Database {
    /// Stores `item`, replacing an item with the same id (EF-29).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) or [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn remember(&self, item: &MemoryItem) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO memory_items (id, kind, content, source_session, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                item.id.as_str(),
                kind_to_sql(item.kind),
                item.content,
                item.source_session.as_ref().map(SessionId::as_str),
                to_sql(item.created_at_ms)?,
            ],
        )?;
        Ok(())
    }

    /// All memory items, oldest first.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn list_memory(&self) -> Result<Vec<MemoryItem>> {
        let mut statement = self.conn.prepare(
            "SELECT id, kind, content, source_session, created_at_ms
             FROM memory_items ORDER BY created_at_ms, id",
        )?;
        let items = statement
            .query_map([], |row| {
                Ok(MemoryItem {
                    id: MemoryId::new(row.get::<_, String>(0)?),
                    kind: kind_from_sql(&row.get::<_, String>(1)?)?,
                    content: row.get(2)?,
                    source_session: row.get::<_, Option<String>>(3)?.map(SessionId::new),
                    created_at_ms: from_sql(row.get(4)?)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(items)
    }

    /// Deletes the memory item `id`; `false` when it did not exist.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn forget(&self, id: &MemoryId) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM memory_items WHERE id = ?1", [id.as_str()])?
            > 0)
    }

    /// Deletes every memory item (`memory.clear`).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn clear_memory(&self) -> Result<()> {
        self.conn.execute("DELETE FROM memory_items", [])?;
        Ok(())
    }
}

fn kind_to_sql(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Preference => "preference",
        MemoryKind::Request => "request",
    }
}

/// Reads a kind written by [`kind_to_sql`]; any other value means the
/// database was changed outside Jarvis, and is an error, never a guess.
fn kind_from_sql(kind: &str) -> rusqlite::Result<MemoryKind> {
    match kind {
        "preference" => Ok(MemoryKind::Preference),
        "request" => Ok(MemoryKind::Request),
        other => Err(rusqlite::Error::FromSqlConversionFailure(
            1,
            rusqlite::types::Type::Text,
            format!("unknown memory kind {other:?}").into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::StorageError;

    #[test]
    fn memory_remember_forget_clear() {
        let db = Database::open_in_memory().unwrap();
        db.conn
            .execute(
                "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms) VALUES ('s1', 'local', '', 0, 0)",
                [],
            )
            .unwrap();
        let item = |id: &str, at: u64| MemoryItem {
            id: MemoryId::new(id),
            kind: MemoryKind::Preference,
            content: "aime le café".into(),
            source_session: Some(SessionId::new("s1")),
            created_at_ms: at,
        };
        db.remember(&item("m1", 1)).unwrap();
        db.remember(&item("m2", 2)).unwrap();
        assert_eq!(db.list_memory().unwrap(), [item("m1", 1), item("m2", 2)]);
        assert!(db.forget(&MemoryId::new("m1")).unwrap());
        assert!(!db.forget(&MemoryId::new("m1")).unwrap());
        db.clear_memory().unwrap();
        assert_eq!(db.list_memory().unwrap(), []);
    }

    #[test]
    fn unknown_memory_kind_is_an_error() {
        let db = Database::open_in_memory().unwrap();
        db.conn
            .execute(
                "INSERT INTO memory_items (id, kind, content, created_at_ms) VALUES ('m1', 'bogus', 'x', 0)",
                [],
            )
            .unwrap();
        assert!(matches!(db.list_memory(), Err(StorageError::Sqlite(_))));
    }

    #[test]
    fn negative_timestamp_is_an_error() {
        let db = Database::open_in_memory().unwrap();
        db.conn
            .execute(
                "INSERT INTO memory_items (id, kind, content, created_at_ms) VALUES ('m1', 'request', 'x', -5)",
                [],
            )
            .unwrap();
        assert!(matches!(db.list_memory(), Err(StorageError::Sqlite(_))));
    }
}
