//! The database adapter's errors. A leaf: it names `rusqlite` and
//! `rusqlite_migration`, and nothing of Jarvis, so the crate's shared error
//! type names no crate that reaches outside its module (AGENTS.md, « Edges
//! hold the outside »).

/// An SQLite call failed.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct SqliteError(#[from] rusqlite::Error);

/// The database schema could not be brought up to date.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct MigrationError(#[from] rusqlite_migration::Error);
