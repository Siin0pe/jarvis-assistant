//! Conversions between Jarvis's values and SQLite's, shared by the history
//! and the memory.

use jarvis_protocol::Timestamp;

use super::error::{MigrationError, SqliteError};
use crate::error::{Result, StorageError};

/// Milliseconds to an SQLite integer.
pub(super) fn to_sql(at: Timestamp) -> Result<i64> {
    i64::try_from(at.get()).map_err(|_too_large| StorageError::Timestamp(at.get()))
}

/// SQLite integer back to milliseconds. Values are written by [`to_sql`];
/// a negative one means the database was changed outside Jarvis, and is an
/// error, never a guess.
pub(super) fn from_sql(ms: i64) -> rusqlite::Result<Timestamp> {
    u64::try_from(ms).map(Timestamp::new).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Integer, Box::new(err))
    })
}

/// `?` on an SQLite call or a migration: the outside error enters the crate's
/// here, in the module that owns the database, so `error` names no outside
/// crate (docs/rules/code.md, « Edges hold the outside »).
pub(crate) trait Db<T> {
    /// The result with the crate's error.
    fn db(self) -> Result<T>;
}

impl<T> Db<T> for std::result::Result<T, rusqlite::Error> {
    fn db(self) -> Result<T> {
        self.map_err(|err| StorageError::from(SqliteError::from(err)))
    }
}

impl<T> Db<T> for std::result::Result<T, rusqlite_migration::Error> {
    fn db(self) -> Result<T> {
        self.map_err(|err| StorageError::from(MigrationError::from(err)))
    }
}
