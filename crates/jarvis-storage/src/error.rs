//! Errors of the storage layer.

use std::io;
use std::path::PathBuf;

/// Why a storage operation failed.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// The system reports no local application data folder.
    #[error("no local application data folder on this system")]
    NoDataDir,
    /// A file or folder could not be read, written or created.
    #[error("cannot access {}: {source}", .path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: io::Error,
    },
    /// A TOML file does not match its type: syntax, missing or unknown field.
    #[error("invalid {}: {source}", .path.display())]
    TomlRead {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: toml::de::Error,
    },
    /// A value could not be written as TOML.
    #[error("cannot write {} as TOML: {source}", .path.display())]
    TomlWrite {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: toml::ser::Error,
    },
    /// The SQLite database failed.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The database schema could not be brought up to date.
    #[error("database migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    /// A turn stored as JSON could not be read or written.
    #[error("invalid stored turn: {0}")]
    Json(#[from] serde_json::Error),
    /// A timestamp does not fit in an SQLite integer.
    #[error("timestamp {0} is out of range")]
    Timestamp(u64),
    /// The system credential store failed or could not be reached.
    #[error("credential store error: {0}")]
    Secret(#[from] keyring_core::Error),
    /// The log files asked for cannot be written: fewer than two files
    /// kept, or a rotation size of zero.
    #[error("invalid log files: {0}")]
    LogFiles(&'static str),
    /// `RUST_LOG` holds a filter that cannot be read.
    #[error("invalid RUST_LOG: {0}")]
    LogLevel(String),
    /// Another logger already runs in this process.
    #[error("cannot install the logger: {0}")]
    Logger(#[from] tracing_subscriber::util::TryInitError),
}

/// Result of a storage operation.
pub type Result<T> = std::result::Result<T, StorageError>;
