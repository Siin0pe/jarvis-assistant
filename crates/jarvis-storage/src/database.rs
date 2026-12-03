//! The SQLite database `jarvis.db`: sessions, turns and long-term memory.
//!
//! The schema is versioned with `PRAGMA user_version` through
//! `rusqlite_migration`. A migration, once released, is never edited: a
//! change adds a new one at the end of the migration list.
//!
//! Each turn is stored as the JSON of [`Turn`](jarvis_protocol::Turn), next to the columns used for
//! sorting and listing, so the protocol type stays the single definition.

mod history;
mod memory;

use std::path::Path;

use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::error::{Result, StorageError};

pub use history::HistoryQuery;

/// Schema migrations, oldest first.
const MIGRATION_LIST: &[M<'static>] = &[M::up(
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
)];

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
    /// [`StorageError::Sqlite`] when the file cannot be opened, and
    /// [`StorageError::Migration`] when the schema cannot be updated.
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

/// Milliseconds to an SQLite integer.
fn to_sql(ms: u64) -> Result<i64> {
    i64::try_from(ms).map_err(|_| StorageError::Timestamp(ms))
}

/// SQLite integer back to milliseconds. Values are written by [`to_sql`];
/// a negative one means the database was changed outside Jarvis, and is an
/// error, never a guess.
fn from_sql(ms: i64) -> rusqlite::Result<u64> {
    u64::try_from(ms).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Integer, Box::new(err))
    })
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
}
