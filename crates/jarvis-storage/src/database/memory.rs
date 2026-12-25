//! Long-term memory items (EF-29): kept once per content, listed newest
//! first by key, recalled by words through SQLite's FTS5.

use jarvis_protocol::{
    MemoryCursor, MemoryId, MemoryItem, MemoryKind, MemoryPage, MemoryRewrite, PageSize, SessionId,
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

use super::Database;
use super::sql::Db;
use super::sql::{from_sql, to_sql};
use crate::error::Result;

/// The columns of an item, in the order [`read_item`] reads them.
const ITEM_COLUMNS: &str = "m.id, m.kind, m.content, m.source_session, m.created_at_ms";

impl Database {
    /// Keeps `items` in one transaction (EF-29). An item whose content is
    /// already kept is not added twice: the kept one takes its date and
    /// session. A session that is not in the history (its record failed, or
    /// it was erased) is left out of the item rather than refusing it.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) or [`StorageError::Timestamp`](crate::StorageError::Timestamp).
    pub fn remember(&mut self, items: &[MemoryItem]) -> Result<()> {
        let tx = self.conn.transaction().db()?;
        for item in items {
            let at = to_sql(item.created_at_ms)?;
            let session = item.source_session.as_ref().map(SessionId::as_str);
            let renewed = tx
                .prepare_cached(
                    "UPDATE memory_items
                     SET created_at_ms = ?2, source_session = (SELECT id FROM sessions WHERE id = ?3),
                         kind = CASE WHEN ?4 THEN ?5 ELSE kind END
                     WHERE content = ?1",
                ).db()?
                .execute(params![
                    item.content,
                    at,
                    session,
                    item.kind == MemoryKind::Preference,
                    kind_to_sql(item.kind)
                ]).db()?;
            if renewed == 0 {
                tx.prepare_cached(
                    "INSERT INTO memory_items (id, kind, content, source_session, created_at_ms)
                     VALUES (?1, ?2, ?3, (SELECT id FROM sessions WHERE id = ?4), ?5)",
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

    /// At most `k` items: the preferences, then the requests sharing a word
    /// with `query`; none when `query` has no word. A preference holds
    /// whatever is asked, so it needs no shared word. In each kind, the most
    /// relevant first (FTS5's BM25), then the newest. Words are compared
    /// without case or accents (« cafe » finds « café »).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn recall(&self, query: &str, k: usize) -> Result<Vec<MemoryItem>> {
        let Some(words) = match_any_word(query) else {
            return Ok(Vec::new());
        };
        let mut statement = self
            .conn
            .prepare_cached(&format!(
                "WITH found AS MATERIALIZED (
                 SELECT id, bm25(memory_search) AS score
                 FROM memory_search WHERE memory_search MATCH ?1
             )
             SELECT {ITEM_COLUMNS}
             FROM memory_items m LEFT JOIN found ON found.id = m.id
             WHERE m.kind = ?3 OR found.id IS NOT NULL
             ORDER BY m.kind = ?3 DESC, found.score ASC NULLS LAST,
                      m.created_at_ms DESC, m.id
             LIMIT ?2"
            ))
            .db()?;
        let limit = i64::try_from(k).unwrap_or(i64::MAX);
        let items = statement
            .query_map(
                params![words, limit, kind_to_sql(MemoryKind::Preference)],
                read_item,
            )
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
        let changed = tx
            .execute(
                "UPDATE memory_items SET content = ?2 WHERE id = ?1",
                [id.as_str(), content],
            )
            .db()?;
        if changed == 0 {
            return Ok(MemoryRewrite::Unknown);
        }
        let duplicate: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM memory_items WHERE content = ?2 AND id <> ?1)",
                [id.as_str(), content],
                |row| row.get(0),
            )
            .db()?;
        if duplicate {
            // Dropped without a commit: the text goes back.
            return Ok(MemoryRewrite::Duplicate);
        }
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

/// An FTS5 query matching any word of `query`, each quoted so that no
/// character of the user's text is read as FTS5 syntax (`AND`, `*`, `"`,
/// `:`); `None` when it has no word.
fn match_any_word(query: &str) -> Option<String> {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\""))
        .collect();
    (!words.is_empty()).then(|| words.join(" OR "))
}

fn read_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryItem> {
    Ok(MemoryItem {
        id: MemoryId::new(row.get::<_, String>(0)?),
        kind: kind_from_sql(&row.get::<_, String>(1)?)?,
        content: row.get(2)?,
        source_session: row.get::<_, Option<String>>(3)?.map(SessionId::new),
        created_at_ms: from_sql(row.get(4)?)?,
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
