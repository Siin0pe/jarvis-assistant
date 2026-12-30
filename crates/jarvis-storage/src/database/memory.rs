//! Long-term memory items (EF-29): requests and preferences kept once per
//! content, procedures kept once per task, listed newest first by key,
//! recalled by task words for procedures and by words through SQLite's FTS5
//! for the rest.

use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::{
    MemoryCursor, MemoryId, MemoryItem, MemoryKind, MemoryPage, MemoryRewrite, PageSize, SessionId,
    same_task, task_words_match,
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
    /// the same task in place, rewriting its search entry in the same
    /// transaction. A session that is not in the history (its record failed,
    /// or it was erased) is left out of the item rather than refusing it.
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

    /// At most `k` items: the procedures whose task words all appear in
    /// `query` (newest first), then the preferences, then the requests
    /// sharing a word with `query`; none when `query` has no word or `k` is
    /// zero. A preference holds whatever is asked, so it needs no shared
    /// word. In each non-procedure kind, the most relevant first (FTS5's
    /// BM25), then the newest. Words are compared without case or accents
    /// (« cafe » finds « café »).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite).
    pub fn recall(&self, query: &str, k: usize) -> Result<Vec<MemoryItem>> {
        if k == 0 {
            return Ok(Vec::new());
        }
        let Some(words) = match_any_word(query) else {
            return Ok(Vec::new());
        };
        let procedure_kind = kind_to_sql(MemoryKind::Procedure);
        let mut items = Vec::new();
        {
            let mut proc_statement = self
                .conn
                .prepare_cached(&format!(
                    "SELECT {ITEM_COLUMNS} FROM memory_items m
                     WHERE m.kind = ?1
                     ORDER BY m.created_at_ms DESC, m.id"
                ))
                .db()?;
            for row in proc_statement.query_map([procedure_kind], read_item).db()? {
                let item = row.db()?;
                if item
                    .task
                    .as_deref()
                    .is_some_and(|task| task_words_match(task, query))
                {
                    items.push(item);
                    if items.len() == k {
                        return Ok(items);
                    }
                }
            }
        }
        let remaining = k - items.len();
        let mut statement = self
            .conn
            .prepare_cached(&format!(
                "WITH found AS MATERIALIZED (
                 SELECT id, bm25(memory_search) AS score
                 FROM memory_search WHERE memory_search MATCH ?1
             )
             SELECT {ITEM_COLUMNS}
             FROM memory_items m LEFT JOIN found ON found.id = m.id
             WHERE m.kind <> ?4 AND (m.kind = ?3 OR found.id IS NOT NULL)
             ORDER BY m.kind = ?3 DESC, found.score ASC NULLS LAST,
                      m.created_at_ms DESC, m.id
             LIMIT ?2"
            ))
            .db()?;
        let limit = i64::try_from(remaining).unwrap_or(i64::MAX);
        let others = statement
            .query_map(
                params![
                    words,
                    limit,
                    kind_to_sql(MemoryKind::Preference),
                    procedure_kind,
                ],
                read_item,
            )
            .db()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .db()?;
        items.extend(others);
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

/// Keeps one procedure in `tx`: replaces the procedure of the same task in
/// place (rewriting its `memory_search` entry) or inserts a new one.
fn remember_procedure(
    tx: &rusqlite::Transaction<'_>,
    item: &MemoryItem,
    at: i64,
    session: Option<&str>,
) -> Result<()> {
    let procedure_kind = kind_to_sql(MemoryKind::Procedure);
    let existing = {
        let mut find = tx
            .prepare_cached("SELECT id, task FROM memory_items WHERE kind = ?1")
            .db()?;
        let mut rows = find.query([procedure_kind]).db()?;
        let mut matched = None;
        while let Some(row) = rows.next().db()? {
            let id: String = row.get(0).db()?;
            let task: Option<String> = row.get(1).db()?;
            if task
                .as_deref()
                .zip(item.task.as_deref())
                .is_some_and(|(old, new)| same_task(old, new))
            {
                matched = Some(id);
                break;
            }
        }
        matched
    };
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

/// An FTS5 query matching any word of `query`, each quoted so that no
/// character of the user's text is read as FTS5 syntax (`AND`, `*`, `"`,
/// `:`); `None` when it has no word. Jarvis's name is left out: every request
/// woken by it carries it (ADR-0197), and it would match every item that
/// does. The name alone gives the empty phrase, which matches no item and
/// still lets the preferences through.
fn match_any_word(query: &str) -> Option<String> {
    // Apostrophes stay until the name is left out: « J'arvis » is one word.
    let apostrophe = |c: char| matches!(c, '\'' | '\u{2019}');
    let said: Vec<&str> = query
        .split(|c: char| !c.is_alphanumeric() && !apostrophe(c))
        .filter(|word| word.contains(char::is_alphanumeric))
        .collect();
    if said.is_empty() {
        return None;
    }
    let asked: Vec<String> = said
        .into_iter()
        .filter(|word| !is_spoken_name(&word.to_lowercase().replace('\u{2019}', "'")))
        .flat_map(|word| word.split(apostrophe))
        .filter(|word| !word.is_empty())
        .map(|word| format!("\"{word}\""))
        .collect();
    Some(if asked.is_empty() {
        "\"\"".to_owned()
    } else {
        asked.join(" OR ")
    })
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
