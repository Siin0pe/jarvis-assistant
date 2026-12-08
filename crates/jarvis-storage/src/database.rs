//! The SQLite database `jarvis.db`: sessions, turns and long-term memory.
//!
//! The schema is versioned with `PRAGMA user_version` through
//! `rusqlite_migration`. A migration, once released, is never edited: a
//! change adds a new one at the end of the migration list.
//!
//! Each turn is stored as the JSON of [`Turn`](jarvis_protocol::Turn), next to the columns used for
//! sorting and listing, so the protocol type stays the single definition.

#[cfg(test)]
mod fixtures;
mod history;
mod listing;
mod memory;
mod sql;

use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::error::Result;

/// Schema migrations, oldest first.
const MIGRATION_LIST: &[M<'static>] = &[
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
    // A session's delete clears the source of its memory items
    // (`ON DELETE SET NULL`): found by this index, not by a scan (JAR-157).
    M::up("CREATE INDEX memory_by_source ON memory_items (source_session);"),
    // JAR-10: the memory listed newest first, an item found by its content
    // (a request remembered again is not kept twice), and searched by
    // words for the recall. The search index copies the content: an
    // external-content FTS5 table would follow `memory_items`' rowid, which
    // `VACUUM` may change on a table whose key is not an integer
    // (sqlite.org/fts5.html §4.4.3, sqlite.org/lang_vacuum.html). A new
    // item reaches it by a trigger; `forget` and `clear` delete from both
    // tables themselves: `id` is not indexed in FTS5, so a delete trigger
    // would scan the whole index once per row, and `memory.clear` would
    // take quadratic time. Jarvis never changes an item's content.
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
];

const MIGRATIONS: Migrations<'static> = Migrations::from_slice(MIGRATION_LIST);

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
        let conn = Connection::open(path)?;
        // WAL: readers do not block the writer (sqlite.org/wal.html).
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    /// Opens a database in memory, for tests.
    ///
    /// # Errors
    ///
    /// Same as [`Database::open`].
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    /// `rusqlite` already sets a 5 s busy timeout on every connection, so a
    /// second process (the CLI) waits for a write lock instead of failing
    /// at once with `SQLITE_BUSY`; the `busy_timeout_is_set` test keeps
    /// that true across `rusqlite` updates.
    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        MIGRATIONS.to_latest(&mut conn)?;
        Ok(Self { conn })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
