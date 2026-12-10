//! Long-term memory items (EF-29): kept once per content, listed newest
//! first by key, recalled by words through SQLite's FTS5 (JAR-10).

use jarvis_protocol::{
    MemoryCursor, MemoryId, MemoryItem, MemoryKind, MemoryPage, PageSize, SessionId,
};
use rusqlite::params;

use super::sql::{from_sql, to_sql};
use super::{Database, Db};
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

    /// At most `k` items sharing a word with `query`, the most relevant
    /// first (FTS5's BM25), then the newest; none when `query` has no word.
    /// Words are compared without case or accents (« cafe » finds « café »).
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
                "SELECT {ITEM_COLUMNS}
             FROM memory_search s JOIN memory_items m ON m.id = s.id
             WHERE memory_search MATCH ?1
             ORDER BY bm25(memory_search), m.created_at_ms DESC, m.id
             LIMIT ?2"
            ))
            .db()?;
        let limit = i64::try_from(k).unwrap_or(i64::MAX);
        let items = statement
            .query_map(params![words, limit], read_item)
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
        // the pair is unique, as `history.list`'s (JAR-69).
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

    fn with_session() -> Database {
        let db = Database::open_in_memory().unwrap();
        db.conn
            .execute(
                "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms) VALUES ('s1', 'local', '', 0, 0)",
                [],
            )
            .unwrap();
        db
    }

    fn item(id: &str, content: &str, at: u64) -> MemoryItem {
        MemoryItem {
            id: MemoryId::new(id),
            kind: MemoryKind::Request,
            content: content.into(),
            source_session: Some(SessionId::new("s1")),
            created_at_ms: at,
        }
    }

    fn search_entries(db: &Database) -> i64 {
        db.conn
            .query_row("SELECT COUNT(*) FROM memory_search", [], |row| row.get(0))
            .unwrap()
    }

    fn page(size: u32) -> PageSize {
        PageSize::new(size).unwrap()
    }

    #[test]
    fn a_request_remembered_as_a_preference_takes_its_kind_and_keeps_it() {
        let mut db = with_session();
        db.remember(&[item("m1", "appelle-moi Armand", 1)]).unwrap();
        let preference = MemoryItem {
            kind: MemoryKind::Preference,
            ..item("m2", "appelle-moi Armand", 2)
        };
        db.remember(std::slice::from_ref(&preference)).unwrap();
        // The same words said again, then kept at a close.
        db.remember(&[item("m3", "appelle-moi Armand", 3)]).unwrap();
        let all = db.list_memory(None, page(10)).unwrap();
        assert_eq!(
            all.items,
            [MemoryItem {
                kind: MemoryKind::Preference,
                ..item("m1", "appelle-moi Armand", 3)
            }]
        );
    }

    #[test]
    fn memory_remember_forget_clear() {
        let mut db = with_session();
        db.remember(&[item("m1", "aime le café", 1), item("m2", "joue du jazz", 2)])
            .unwrap();
        let all = db.list_memory(None, page(10)).unwrap();
        assert_eq!(
            all.items,
            [item("m2", "joue du jazz", 2), item("m1", "aime le café", 1)]
        );
        assert_eq!((all.total, all.next), (2, None));
        assert!(db.forget(&MemoryId::new("m1")).unwrap());
        assert!(!db.forget(&MemoryId::new("m1")).unwrap());
        assert_eq!(db.recall("café", 4).unwrap(), []);
        assert_eq!(search_entries(&db), 1);
        db.clear_memory().unwrap();
        assert_eq!(db.list_memory(None, page(10)).unwrap().total, 0);
        assert_eq!(db.recall("jazz", 4).unwrap(), []);
        assert_eq!(search_entries(&db), 0);
    }

    #[test]
    fn a_request_remembered_again_is_kept_once_with_its_new_date() {
        let mut db = with_session();
        db.remember(&[item("m1", "mets du jazz", 1)]).unwrap();
        db.remember(&[item("m2", "mets du jazz", 5)]).unwrap();
        let all = db.list_memory(None, page(10)).unwrap();
        assert_eq!(all.items, [item("m1", "mets du jazz", 5)]);
        // The search index follows: one entry, found once.
        assert_eq!(
            db.recall("jazz", 4).unwrap(),
            [item("m1", "mets du jazz", 5)]
        );
    }

    #[test]
    fn an_item_of_a_session_not_in_the_history_keeps_no_session() {
        let mut db = Database::open_in_memory().unwrap();
        db.remember(&[item("m1", "mets du jazz", 1)]).unwrap();
        let kept = db.list_memory(None, page(1)).unwrap().items;
        assert_eq!(kept[0].source_session, None);
    }

    #[test]
    fn recall_ranks_by_shared_words_ignoring_case_and_accents() {
        let mut db = with_session();
        db.remember(&[
            item("m1", "Rappelle-moi d'appeler Léa", 1),
            item("m2", "Quelle météo demain à Paris", 2),
            item("m3", "Quelle météo demain à Lyon", 3),
            item("m4", "Joue du jazz", 4),
        ])
        .unwrap();
        let found = db.recall("meteo LYON", 4).unwrap();
        let ids: Vec<&str> = found.iter().map(|item| item.id.as_str()).collect();
        // m3 shares both words, m2 one: m3 first; m1 and m4 none.
        assert_eq!(ids, ["m3", "m2"]);
        assert_eq!(db.recall("meteo lyon", 1).unwrap().len(), 1);
        assert_eq!(db.recall("lea", 4).unwrap()[0].id.as_str(), "m1");
    }

    #[test]
    fn recall_reads_no_syntax_from_the_query() {
        let mut db = with_session();
        db.remember(&[item("m1", "joue du jazz", 1)]).unwrap();
        for query in [
            "jazz\" OR \"x",
            "jazz*",
            "content:jazz",
            "NEAR(jazz)",
            "-jazz",
        ] {
            assert_eq!(db.recall(query, 4).unwrap().len(), 1, "{query}");
        }
        assert_eq!(db.recall(" ?! ", 4).unwrap(), []);
        assert_eq!(db.recall("AND", 4).unwrap(), []);
    }

    #[test]
    fn list_pages_newest_first_without_skipping_a_shared_millisecond() {
        let mut db = with_session();
        db.remember(&[
            item("a", "un", 1),
            item("b", "deux", 2),
            item("c", "trois", 2),
            item("d", "quatre", 3),
        ])
        .unwrap();
        let first = db.list_memory(None, page(2)).unwrap();
        let ids: Vec<&str> = first.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!((ids, first.total), (vec!["d", "b"], 4));
        let second = db.list_memory(first.next.as_ref(), page(2)).unwrap();
        let ids: Vec<&str> = second.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!((ids, second.next), (vec!["c", "a"], None));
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
        assert!(matches!(
            db.list_memory(None, page(10)),
            Err(StorageError::Sqlite(_))
        ));
        assert!(matches!(db.recall("x", 4), Err(StorageError::Sqlite(_))));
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
        assert!(matches!(
            db.list_memory(None, page(10)),
            Err(StorageError::Sqlite(_))
        ));
    }
}
