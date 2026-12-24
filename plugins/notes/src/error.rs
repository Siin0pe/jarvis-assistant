//! Why a note operation was not done, as the model reads it.

use std::io;
use std::path::PathBuf;

/// A refused or failed operation.
#[derive(Debug, thiserror::Error)]
pub enum NotesError {
    /// An argument the model gave that names nothing usable.
    #[error("{0}")]
    Invalid(String),
    /// The plugin's file is not one this build can read.
    #[error("{path:?} is not a readable notes file: {reason}")]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// What is wrong with it, never a note's text.
        reason: String,
    },
    /// The plugin's file cannot be read or written.
    #[error("{path:?}: {source}")]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
}
