//! Long-term memory items (EF-29): requests and preferences kept once per
//! content, procedures kept once per exact task name, listed newest first by
//! key, recalled newest first for preferences and procedures.

use jarvis_protocol::{
    MemoryCursor, MemoryId, MemoryItem, MemoryKind, MemoryPage, MemoryRewrite, PageSize, SessionId,
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

use super::Database;
use super::sql::Db;
use super::sql::{from_sql, to_sql};
use crate::error::Result;

/// The columns of an item, in the order [`read_item`] reads them.
const ITEM_COLUMNS: &str = "m.id, m.kind, m.content, m.task, m.source_session, m.created_at_ms";

impl Database {
    /// Keeps `items` in one `Immediate` transaction (EF-29). A request or
    /// preference whose content is already kept is not added twice: the kept
    /// one takes its date and session. A procedure replaces the procedure of
    /// the exact same task name in place, rewriting its search entry in the
    /// same transaction. A session that is not in the history (its record
    /// failed, or it was erased) is left out of the item rather than refusing
    /// it.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) or [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn remember(&mut self, items: &[MemoryItem]) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .db()?;
        let procedure_kind = kind_to_sql(MemoryKind::Procedure);
        for item in items {
            let at = to_sql(item.created_at_ms)?;
            let session = item.source_session.as_ref().map(SessionId::as_str);
            if item.kind == MemoryKind::Procedure {
                remember_procedure(&tx, item, at, session)?;
                continue;
            }
            let renewed = tx
                .prepare_cached(
                    "UPDATE memory_items
                     SET created_at_ms = ?2,
                         source_session = (SELECT id FROM sessions WHERE id = ?3),
                         kind = CASE WHEN ?4 THEN ?5 ELSE kind END
                     WHERE kind <> ?6 AND content = ?1",
                )
                .db()?
                .execute(params![
                    item.content,
                    at,
                    session,
                    item.kind == MemoryKind::Preference,
                    kind_to_sql(item.kind),
                    procedure_kind,
                ])
                .db()?;
            if renewed == 0 {
                tx.prepare_cached(
                    "INSERT INTO memory_items
                        (id, kind, content, task, source_session, created_at_ms)
                     VALUES (?1, ?2, ?3, NULL, (SELECT id FROM sessions WHERE id = ?4), ?5)",
                )
                .db()?
                .execute(params![
                    item.id.as_str(),
                    kind_to_sql(item.kind),
                    item.content,
                    session,
                    at
                ])
                .db()?;
            }
        }
        tx.commit().db()?;
        Ok(())
    }

    /// At most `k` items: the preferences and procedures, newest first;
    /// requests are never recalled.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn recall(&self, k: usize) -> Result<Vec<MemoryItem>> {
        if k == 0 {
            return Ok(Vec::new());
        }
        let mut statement = self
            .conn
            .prepare_cached(&format!(
                "SELECT {ITEM_COLUMNS} FROM memory_items m
                 WHERE m.kind <> ?2
                 ORDER BY m.created_at_ms DESC, m.id
                 LIMIT ?1"
            ))
            .db()?;
        let limit = i64::try_from(k).unwrap_or(i64::MAX);
        let items = statement
            .query_map(params![limit, kind_to_sql(MemoryKind::Request)], read_item)
            .db()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .db()?;
        Ok(items)
    }

    /// One page of the items, newest first then by identifier, after
    /// `after`, with the count of all items (`memory.list`).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) or [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn list_memory(&self, after: Option<&MemoryCursor>, limit: PageSize) -> Result<MemoryPage> {
        let limit = limit.get();
        // Keyset paging on (created_at_ms DESC, id ASC), the listing order:
        // the pair is unique, as `history.list`'s.
        let (after_ms, after_id) = match after {
            Some(cursor) => (
                Some(to_sql(cursor.created_at_ms)?),
                Some(cursor.id.as_str()),
            ),
            None => (None, None),
        };
        let mut statement = self
            .conn
            .prepare_cached(&format!(
                "SELECT {ITEM_COLUMNS} FROM memory_items m
             WHERE (?1 IS NULL
                    OR m.created_at_ms < ?1
                    OR (m.created_at_ms = ?1 AND m.id > ?2))
             ORDER BY m.created_at_ms DESC, m.id
             LIMIT ?3"
            ))
            .db()?;
        let mut items = statement
            .query_map(params![after_ms, after_id, i64::from(limit) + 1], read_item)
            .db()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .db()?;
        let more = items.len() > limit as usize;
        items.truncate(limit as usize);
        let next = items.last().filter(|_| more).map(MemoryCursor::after);
        // Read as `u32` by rusqlite, which refuses a count out of range.
        let total = self
            .conn
            .query_row("SELECT COUNT(*) FROM memory_items", [], |row| row.get(0))
            .db()?;
        Ok(MemoryPage { items, total, next })
    }

    /// The memory item `id`; `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn memory_item(&self, id: &MemoryId) -> Result<Option<MemoryItem>> {
        let item = self
            .conn
            .query_row(
                &format!("SELECT {ITEM_COLUMNS} FROM memory_items m WHERE m.id = ?1"),
                [id.as_str()],
                read_item,
            )
            .optional()
            .db()?;
        Ok(item)
    }

    /// Gives the memory item `id` the text `content` and rewrites its search
    /// entry, which no trigger follows: both or neither. Nothing changes when
    /// another item has this text. The transaction takes the write lock from
    /// its start, since the history writes the same database.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn update_memory(&mut self, id: &MemoryId, content: &str) -> Result<MemoryRewrite> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .db()?;
        let kind: Option<String> = tx
            .query_row(
                "SELECT kind FROM memory_items WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()
            .db()?;
        let Some(kind) = kind else {
            return Ok(MemoryRewrite::Unknown);
        };
        let kind = kind_from_sql(&kind).db()?;
        if kind != MemoryKind::Procedure {
            let duplicate: bool = tx
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM memory_items
                        WHERE kind <> ?3 AND content = ?2 AND id <> ?1
                    )",
                    params![id.as_str(), content, kind_to_sql(MemoryKind::Procedure)],
                    |row| row.get(0),
                )
                .db()?;
            if duplicate {
                return Ok(MemoryRewrite::Duplicate);
            }
        }
        tx.execute(
            "UPDATE memory_items SET content = ?2 WHERE id = ?1",
            [id.as_str(), content],
        )
        .db()?;
        tx.execute("DELETE FROM memory_search WHERE id = ?1", [id.as_str()])
            .db()?;
        tx.execute(
            "INSERT INTO memory_search (id, content) VALUES (?1, ?2)",
            [id.as_str(), content],
        )
        .db()?;
        tx.commit().db()?;
        Ok(MemoryRewrite::Done)
    }

    /// Deletes the memory item `id` and its search entry; `false` when it
    /// did not exist.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn forget(&mut self, id: &MemoryId) -> Result<bool> {
        let tx = self.conn.transaction().db()?;
        let deleted = tx
            .execute("DELETE FROM memory_items WHERE id = ?1", [id.as_str()])
            .db()?;
        tx.execute("DELETE FROM memory_search WHERE id = ?1", [id.as_str()])
            .db()?;
        tx.commit().db()?;
        Ok(deleted > 0)
    }

    /// Deletes every memory item and the whole search index
    /// (`memory.clear`).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn clear_memory(&mut self) -> Result<()> {
        let tx = self.conn.transaction().db()?;
        tx.execute("DELETE FROM memory_items", []).db()?;
        tx.execute("DELETE FROM memory_search", []).db()?;
        tx.commit().db()?;
        Ok(())
    }
}

/// Keeps one procedure in `tx`: replaces the procedure of the exact same task
/// name in place (rewriting its `memory_search` entry) or inserts a new one.
fn remember_procedure(
    tx: &rusqlite::Transaction<'_>,
    item: &MemoryItem,
    at: i64,
    session: Option<&str>,
) -> Result<()> {
    let procedure_kind = kind_to_sql(MemoryKind::Procedure);
    let existing: Option<String> = tx
        .prepare_cached(
            "SELECT id FROM memory_items
             WHERE kind = ?1 AND task = ?2
             ORDER BY id
             LIMIT 1",
        )
        .db()?
        .query_row(params![procedure_kind, item.task.as_deref()], |row| {
            row.get(0)
        })
        .optional()
        .db()?;
    if let Some(existing_id) = existing {
        tx.prepare_cached(
            "UPDATE memory_items
             SET task = ?2, content = ?3, created_at_ms = ?4,
                 source_session = (SELECT id FROM sessions WHERE id = ?5)
             WHERE id = ?1",
        )
        .db()?
        .execute(params![
            existing_id,
            item.task.as_deref(),
            item.content,
            at,
            session,
        ])
        .db()?;
        tx.prepare_cached("DELETE FROM memory_search WHERE id = ?1")
            .db()?
            .execute([existing_id.as_str()])
            .db()?;
        tx.prepare_cached("INSERT INTO memory_search (id, content) VALUES (?1, ?2)")
            .db()?
            .execute([existing_id.as_str(), item.content.as_str()])
            .db()?;
    } else {
        tx.prepare_cached(
            "INSERT INTO memory_items
                (id, kind, content, task, source_session, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, (SELECT id FROM sessions WHERE id = ?5), ?6)",
        )
        .db()?
        .execute(params![
            item.id.as_str(),
            procedure_kind,
            item.content,
            item.task.as_deref(),
            session,
            at,
        ])
        .db()?;
    }
    Ok(())
}

fn read_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryItem> {
    Ok(MemoryItem {
        id: MemoryId::new(row.get::<_, String>(0)?),
        kind: kind_from_sql(&row.get::<_, String>(1)?)?,
        content: row.get(2)?,
        task: row.get(3)?,
        source_session: row.get::<_, Option<String>>(4)?.map(SessionId::new),
        created_at_ms: from_sql(row.get(5)?)?,
    })
}

fn kind_to_sql(kind: MemoryKind) -> &'static str {
    kind.as_str()
}

/// Reads a kind written by [`kind_to_sql`]; any other value means the
/// database was changed outside Jarvis, and is an error, never a guess.
fn kind_from_sql(kind: &str) -> rusqlite::Result<MemoryKind> {
    MemoryKind::from_name(kind).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            1,
            rusqlite::types::Type::Text,
            format!("unknown memory kind {kind:?}").into(),
        )
    })
}

#[cfg(test)]
mod tests;
