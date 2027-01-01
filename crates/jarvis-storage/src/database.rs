//! The SQLite database `jarvis.db`: sessions, turns and long-term memory.
//!
//! The schema is versioned with `PRAGMA user_version` through
//! `rusqlite_migration`. A migration, once released, is never edited or
//! reordered: a change adds a new one at the end of `MIGRATIONS`.
//!
//! Each turn is stored as the JSON of [`Turn`](jarvis_protocol::Turn), next to the columns used for
//! sorting and listing, so the protocol type stays the single definition.

pub(crate) mod error;
#[cfg(test)]
mod fixtures;
mod history;
mod listing;
mod memory;
mod preview;
mod sql;

use std::path::Path;
use std::sync::LazyLock;

use rusqlite::{Connection, Transaction};
use rusqlite_migration::{HookResult, M, Migrations};

pub use self::error::{MigrationError, SqliteError};
use crate::error::Result;
use sql::Db;

/// Schema migrations, oldest first. A released migration is never edited or
/// reordered: a change appends a new entry at the end of this vector.
///
/// Built once in a `LazyLock` because `M::up_with_hook` is not `const`.
static MIGRATIONS: LazyLock<Migrations<'static>> = LazyLock::new(|| {
    Migrations::new(vec![
        // 1: initial schema (sessions, turns, memory).
        M::up(
            "CREATE TABLE sessions (
        id            TEXT PRIMARY KEY NOT NULL,
        profile       TEXT NOT NULL,
        preview       TEXT NOT NULL,
        created_at_ms INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX sessions_by_update ON sessions (updated_at_ms DESC);

    CREATE TABLE turns (
        id            TEXT PRIMARY KEY NOT NULL,
        session_id    TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
        position      INTEGER NOT NULL,
        started_at_ms INTEGER NOT NULL,
        data          TEXT NOT NULL,
        UNIQUE (session_id, position)
    ) STRICT;

    CREATE TABLE memory_items (
        id             TEXT PRIMARY KEY NOT NULL,
        kind           TEXT NOT NULL,
        content        TEXT NOT NULL,
        source_session TEXT REFERENCES sessions (id) ON DELETE SET NULL,
        created_at_ms  INTEGER NOT NULL
    ) STRICT;",
        ),
        // 2: a session's delete clears the source of its memory items
        // (`ON DELETE SET NULL`): found by this index, not by a scan.
        M::up("CREATE INDEX memory_by_source ON memory_items (source_session);"),
        // 3: the memory listed newest first, an item found by its content
        // (a request remembered again is not kept twice), and searched by
        // words for the recall. The search index copies the content: an
        // external-content FTS5 table would follow `memory_items`' rowid, which
        // `VACUUM` may change on a table whose key is not an integer
        // (sqlite.org/fts5.html §4.4.3, sqlite.org/lang_vacuum.html). A new
        // item reaches it by a trigger; `forget` and `clear` delete from both
        // tables themselves: `id` is not indexed in FTS5, so a delete trigger
        // would scan the whole index once per row, and `memory.clear` would
        // take quadratic time. No trigger follows a change of content:
        // `update_memory` rewrites the entry itself.
        M::up(
            "CREATE INDEX memory_by_date ON memory_items (created_at_ms DESC, id);
    CREATE INDEX memory_by_content ON memory_items (content);

    CREATE VIRTUAL TABLE memory_search USING fts5 (
        id UNINDEXED,
        content,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    INSERT INTO memory_search (id, content) SELECT id, content FROM memory_items;

    CREATE TRIGGER memory_search_insert AFTER INSERT ON memory_items BEGIN
        INSERT INTO memory_search (id, content) VALUES (new.id, new.content);
    END;",
        ),
        // 4: a recorded turn is JSON, read back into `Turn`, which refuses
        // an unknown field: each tool result's `isError` becomes its `outcome`.
        // A refusal recorded before reads as a failure: the old shape did not
        // say which it was.
        M::up(
            // `json()`: a subquery gives back text, which would be stored as one.
            "UPDATE turns SET data = json_set(data, '$.toolResults', json((
        SELECT json_group_array(json_set(
            json_remove(result.value, '$.isError'),
            '$.outcome',
            CASE WHEN json_extract(result.value, '$.isError') THEN 'failed' ELSE 'done' END
        ))
        FROM json_each(turns.data, '$.toolResults') AS result
    )))
    WHERE json_array_length(data, '$.toolResults') > 0;",
        ),
        // 5: `history.list` searches the preview folded by Rust, since
        // SQLite's `LIKE` folds ASCII alone. The column is written with the
        // preview from then on; the hook fills the sessions stored before.
        M::up_with_hook(
            "ALTER TABLE sessions ADD COLUMN preview_folded TEXT NOT NULL DEFAULT '';",
            fill_folded_previews,
        ),
        // 6: procedures taught by the user keep the short name of their task
        // beside their steps.
        M::up(
            "ALTER TABLE memory_items ADD COLUMN task TEXT;
    CREATE INDEX memory_by_procedure_task ON memory_items (task) WHERE kind = 'procedure';",
        ),
        // 7: no plugin waits for an answer any more (ADR-0237): a tool
        // result's `awaits` leaves the recorded turns, as `Turn` refuses an
        // unknown field. The question it repeated stays in the turn's call
        // and result.
        M::up(
            "UPDATE turns SET data = json_set(data, '$.toolResults', json((
        SELECT json_group_array(json_remove(result.value, '$.awaits'))
        FROM json_each(turns.data, '$.toolResults') AS result
    )))
    WHERE EXISTS (
        SELECT 1 FROM json_each(turns.data, '$.toolResults') AS result
        WHERE json_type(result.value, '$.awaits') IS NOT NULL
    );",
        ),
    ])
});

/// The folding migration's hook: the preview of every session stored before
/// the folded column takes the form `history.list` searches it in.
fn fill_folded_previews(tx: &Transaction<'_>) -> HookResult {
    let rows = {
        let mut statement = tx.prepare("SELECT id, preview FROM sessions")?;
        statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut update = tx.prepare("UPDATE sessions SET preview_folded = ?2 WHERE id = ?1")?;
    for (id, preview) in rows {
        update.execute(rusqlite::params![id, preview::folded(&preview)])?;
    }
    Ok(())
}

/// An open `jarvis.db`.
///
/// `rusqlite::Connection` blocks: async callers run these methods on a
/// blocking thread (`tokio::task::spawn_blocking`).
#[derive(Debug)]
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Opens or creates the database at `path` and brings its schema up to
    /// date.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`](crate::StorageError::Sqlite) when the file
    /// cannot be opened, and
    /// [`StorageError::Migration`](crate::StorageError::Migration) when the
    /// schema cannot be updated.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).db()?;
        // WAL: readers do not block the writer (sqlite.org/wal.html).
        conn.pragma_update(None, "journal_mode", "WAL").db()?;
        Self::init(conn)
    }

    /// Opens a database in memory, for tests.
    ///
    /// # Errors
    ///
    /// Same as [`Database::open`].
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory().db()?)
    }

    /// `rusqlite` already sets a 5 s busy timeout on every connection, so a
    /// second process (the CLI) waits for a write lock instead of failing
    /// at once with `SQLITE_BUSY`; the `busy_timeout_is_set` test keeps
    /// that true across `rusqlite` updates.
    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON").db()?;
        MIGRATIONS.to_latest(&mut conn).db()?;
        Ok(Self { conn })
    }
}

#[cfg(test)]
mod tests {
    use super::{Connection, Database, MIGRATIONS};

    #[test]
    fn a_turn_recorded_with_is_error_is_read_with_its_outcome() {
        use jarvis_protocol::{ToolOutcome, Turn};

        let mut conn = Connection::open_in_memory().unwrap();
        // Schema version 3: each tool result holds `isError`.
        MIGRATIONS.to_version(&mut conn, 3).unwrap();
        let old = r#"{"id":"t1","sessionId":"s1","input":{"source":"text","text":"x"},
            "lang":"fr","output":"y","status":"done","toolCalls":[],
            "toolResults":[
              {"callId":"a","content":[{"type":"text","text":"ok"}],"isError":false,"undo":null},
              {"callId":"b","content":[],"isError":true,"undo":null}],
            "latency":null,"startedAtMs":1,"endedAtMs":2}"#;
        conn.execute_batch(
            "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms)
             VALUES ('s1', 'local', 'x', 1, 2);",
        )
        .unwrap();
        conn.execute("INSERT INTO turns VALUES ('t1', 's1', 0, 1, ?1)", [old])
            .unwrap();
        MIGRATIONS.to_latest(&mut conn).unwrap();

        let data: String = conn
            .query_row("SELECT data FROM turns", [], |row| row.get(0))
            .unwrap();
        let turn: Turn = serde_json::from_str(&data).unwrap();
        let outcomes: Vec<_> = turn
            .tool_results
            .iter()
            .map(|result| (result.call_id.as_str(), result.outcome))
            .collect();
        assert_eq!(
            outcomes,
            [("a", ToolOutcome::Done), ("b", ToolOutcome::Failed)]
        );
        assert_eq!(turn.tool_results[0].content.len(), 1);
    }

    #[test]
    fn a_turn_recorded_with_an_awaited_answer_is_read_without_it() {
        use jarvis_protocol::Turn;

        let mut conn = Connection::open_in_memory().unwrap();
        // Schema version 6: a tool result may hold `awaits`.
        MIGRATIONS.to_version(&mut conn, 6).unwrap();
        let old = r#"{"id":"t1","sessionId":"s1","input":{"source":"text","text":"x"},
            "lang":"fr","output":"y","status":"done","toolCalls":[],
            "toolResults":[
              {"callId":"a","content":[{"type":"text","text":"Qui ?"}],"outcome":"done",
               "undo":null,"awaits":{"tool":"study.quiz_answer","arguments":{"quizId":"q"}}},
              {"callId":"b","content":[],"outcome":"failed","undo":null}],
            "latency":null,"startedAtMs":1,"endedAtMs":2}"#;
        conn.execute_batch(
            "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms)
             VALUES ('s1', 'local', 'x', 1, 2);",
        )
        .unwrap();
        conn.execute("INSERT INTO turns VALUES ('t1', 's1', 0, 1, ?1)", [old])
            .unwrap();
        MIGRATIONS.to_latest(&mut conn).unwrap();

        let data: String = conn
            .query_row("SELECT data FROM turns", [], |row| row.get(0))
            .unwrap();
        let turn: Turn = serde_json::from_str(&data).unwrap();
        let calls: Vec<_> = turn
            .tool_results
            .iter()
            .map(|result| result.call_id.as_str())
            .collect();
        assert_eq!(calls, ["a", "b"]);
        assert_eq!(turn.tool_results[0].content.len(), 1);
    }

    #[test]
    fn a_preview_stored_before_the_folding_migration_is_folded_by_it() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Schema version 4: no folded preview.
        MIGRATIONS.to_version(&mut conn, 4).unwrap();
        conn.execute(
            "INSERT INTO sessions (id, profile, preview, created_at_ms, updated_at_ms)
             VALUES ('s1', 'local', 'MÉTÉO à Lyon', 1, 2)",
            [],
        )
        .unwrap();
        MIGRATIONS.to_latest(&mut conn).unwrap();

        let folded: String = conn
            .query_row(
                "SELECT preview_folded FROM sessions WHERE id = 's1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(folded, "météo à lyon");
    }

    #[test]
    fn a_frozen_v5_database_opens_without_replaying_earlier_migrations() {
        use jarvis_protocol::HistoryQuery;

        // Frozen schema of a database already at `user_version = 5` on a user's
        // machine (migrations 1 through 5 applied, including `preview_folded`).
        // Built from literal DDL rather than `MIGRATIONS.to_version(5)` so that
        // inserting a new migration ahead of version 5 shifts the `ALTER TABLE
        // sessions ADD COLUMN preview_folded` migration to version 6 and makes
        // `Database::open` fail on the duplicate column.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("jarvis.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE sessions (
                    id             TEXT PRIMARY KEY NOT NULL,
                    profile        TEXT NOT NULL,
                    preview        TEXT NOT NULL,
                    created_at_ms  INTEGER NOT NULL,
                    updated_at_ms  INTEGER NOT NULL,
                    preview_folded TEXT NOT NULL DEFAULT ''
                ) STRICT;
                CREATE INDEX sessions_by_update ON sessions (updated_at_ms DESC);

                CREATE TABLE turns (
                    id            TEXT PRIMARY KEY NOT NULL,
                    session_id    TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
                    position      INTEGER NOT NULL,
                    started_at_ms INTEGER NOT NULL,
                    data          TEXT NOT NULL,
                    UNIQUE (session_id, position)
                ) STRICT;

                CREATE TABLE memory_items (
                    id             TEXT PRIMARY KEY NOT NULL,
                    kind           TEXT NOT NULL,
                    content        TEXT NOT NULL,
                    source_session TEXT REFERENCES sessions (id) ON DELETE SET NULL,
                    created_at_ms  INTEGER NOT NULL
                ) STRICT;
                CREATE INDEX memory_by_source ON memory_items (source_session);
                CREATE INDEX memory_by_date ON memory_items (created_at_ms DESC, id);
                CREATE INDEX memory_by_content ON memory_items (content);

                CREATE VIRTUAL TABLE memory_search USING fts5 (
                    id UNINDEXED,
                    content,
                    tokenize = 'unicode61 remove_diacritics 2'
                );
                CREATE TRIGGER memory_search_insert AFTER INSERT ON memory_items BEGIN
                    INSERT INTO memory_search (id, content) VALUES (new.id, new.content);
                END;

                INSERT INTO sessions (
                    id, profile, preview, preview_folded, created_at_ms, updated_at_ms
                ) VALUES ('s1', 'local', 'MÉTÉO à Lyon', 'météo à lyon', 1, 2);

                PRAGMA user_version = 5;",
            )
            .unwrap();
        }

        let db = Database::open(&path).unwrap();
        let page = db
            .list_sessions(&HistoryQuery {
                query: Some("MÉTÉO"),
                ..HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(page.sessions.len(), 1);
        assert_eq!(page.sessions[0].id.as_str(), "s1");
        assert_eq!(page.sessions[0].preview, "MÉTÉO à Lyon");
    }

    #[test]
    fn a_v5_database_gains_the_task_column_and_keeps_its_memories() {
        use jarvis_protocol::{MemoryId, MemoryItem, MemoryKind, PageSize, Timestamp};

        let mut conn = Connection::open_in_memory().unwrap();
        MIGRATIONS.to_version(&mut conn, 5).unwrap();
        conn.execute(
            "INSERT INTO memory_items (id, kind, content, created_at_ms)
             VALUES ('m1', 'preference', 'sois bref', 1)",
            [],
        )
        .unwrap();
        let mut db = Database::init(conn).unwrap();
        let procedure = MemoryItem {
            id: MemoryId::new("p1"),
            kind: MemoryKind::Procedure,
            content: "d'abord un plan puis des exemples".into(),
            task: Some("fiche de révision".into()),
            source_session: None,
            created_at_ms: Timestamp::new(2),
        };
        db.remember(std::slice::from_ref(&procedure)).unwrap();
        let listed = db.list_memory(None, PageSize::new(10).unwrap()).unwrap();
        assert_eq!(listed.items.len(), 2);
        assert_eq!(listed.items[0], procedure);
        assert_eq!(listed.items[1].id.as_str(), "m1");
        assert_eq!(listed.items[1].task, None);
    }

    #[test]
    fn a_frozen_v6_database_keeps_all_its_memories() {
        use jarvis_protocol::{MemoryId, MemoryItem, MemoryKind, PageSize, Timestamp};

        // Frozen schema of a database already at `user_version = 6` on a
        // user's machine, with existing memories of every kind.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("jarvis.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE sessions (
                    id             TEXT PRIMARY KEY NOT NULL,
                    profile        TEXT NOT NULL,
                    preview        TEXT NOT NULL,
                    created_at_ms  INTEGER NOT NULL,
                    updated_at_ms  INTEGER NOT NULL,
                    preview_folded TEXT NOT NULL DEFAULT ''
                ) STRICT;
                CREATE INDEX sessions_by_update ON sessions (updated_at_ms DESC);

                CREATE TABLE turns (
                    id            TEXT PRIMARY KEY NOT NULL,
                    session_id    TEXT NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
                    position      INTEGER NOT NULL,
                    started_at_ms INTEGER NOT NULL,
                    data          TEXT NOT NULL,
                    UNIQUE (session_id, position)
                ) STRICT;

                CREATE TABLE memory_items (
                    id             TEXT PRIMARY KEY NOT NULL,
                    kind           TEXT NOT NULL,
                    content        TEXT NOT NULL,
                    task           TEXT,
                    source_session TEXT REFERENCES sessions (id) ON DELETE SET NULL,
                    created_at_ms  INTEGER NOT NULL
                ) STRICT;
                CREATE INDEX memory_by_source ON memory_items (source_session);
                CREATE INDEX memory_by_date ON memory_items (created_at_ms DESC, id);
                CREATE INDEX memory_by_content ON memory_items (content);
                CREATE INDEX memory_by_procedure_task ON memory_items (task)
                    WHERE kind = 'procedure';

                CREATE VIRTUAL TABLE memory_search USING fts5 (
                    id UNINDEXED,
                    content,
                    tokenize = 'unicode61 remove_diacritics 2'
                );
                CREATE TRIGGER memory_search_insert AFTER INSERT ON memory_items BEGIN
                    INSERT INTO memory_search (id, content) VALUES (new.id, new.content);
                END;

                INSERT INTO memory_items (id, kind, content, task, created_at_ms) VALUES
                    ('r1', 'request', 'fais une fiche', NULL, 1),
                    ('p1', 'procedure', 'un plan', 'fiche', 2),
                    ('m1', 'preference', 'sois bref', NULL, 3);

                PRAGMA user_version = 6;",
            )
            .unwrap();
        }

        let mut db = Database::open(&path).unwrap();
        let page = db.list_memory(None, PageSize::new(10).unwrap()).unwrap();
        assert_eq!(page.total, 3);
        let ids: Vec<&str> = page.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["m1", "p1", "r1"]);
        let recalled = db.recall(4).unwrap();
        let recalled: Vec<&str> = recalled.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(recalled, ["m1", "p1"]);

        let procedure = |id: &str, task: &str, content: &str, at: u64| MemoryItem {
            id: MemoryId::new(id),
            kind: MemoryKind::Procedure,
            content: content.into(),
            task: Some(task.into()),
            source_session: None,
            created_at_ms: Timestamp::new(at),
        };
        db.remember(&[procedure("p2", "Fiche", "trois points", 4)])
            .unwrap();
        db.remember(&[procedure("p3", "fiche", "un plan puis un exemple", 5)])
            .unwrap();
        let page = db.list_memory(None, PageSize::new(10).unwrap()).unwrap();
        assert_eq!(page.total, 4);
        assert_eq!(
            page.items[0],
            procedure("p1", "fiche", "un plan puis un exemple", 5)
        );
        let ids: Vec<&str> = page.items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["p1", "p2", "m1", "r1"]);
    }

    #[test]
    fn migrations_are_valid() {
        assert!(MIGRATIONS.validate().is_ok());
    }

    #[test]
    fn open_on_disk_uses_wal() {
        let temp = tempfile::tempdir().unwrap();
        let db = Database::open(&temp.path().join("jarvis.db")).unwrap();
        let mode: String = db
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn busy_timeout_is_set() {
        let db = Database::open_in_memory().unwrap();
        let ms: i64 = db
            .conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ms, 5000);
    }

    #[test]
    fn foreign_keys_are_enforced() {
        // A turn of a session that does not exist is refused by SQLite, so
        // the history never holds an orphan turn.
        let db = Database::open_in_memory().unwrap();
        let refused = db.conn.execute(
            "INSERT INTO turns (id, session_id, position, started_at_ms, data)
             VALUES ('t1', 'no-such-session', 0, 0, '{}')",
            [],
        );
        assert!(refused.is_err(), "{refused:?}");
    }

    #[test]
    fn opening_a_folder_as_a_database_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        assert!(matches!(
            Database::open(temp.path()),
            Err(crate::StorageError::Sqlite(_))
        ));
    }
}
