//! Why a Word operation was not done.

/// A refused or failed operation, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum OfficeError {
    /// No `COM` Word on this system, or no Office at all. Defined where a
    /// system can refuse Word, never on Windows, which drives it through `COM`.
    #[cfg(not(windows))]
    #[error("unavailable on this system: {0}")]
    Unavailable(&'static str),
    /// Word is not running: the plugin only drives open documents.
    #[cfg(windows)]
    #[error("Word is not running")]
    WordNotRunning,
    /// No open document matches the name or the path the model gave.
    #[cfg(windows)]
    #[error("no open Word document matches {0}")]
    NoDocument(String),
    /// A path that cannot be resolved.
    #[cfg(windows)]
    #[error("{path:?} is not a usable path: {source}")]
    Path {
        /// The path the model gave.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// A text the edit asks for is not in the document.
    #[cfg(windows)]
    #[error("{0:?} was not found in the document")]
    NotFound(String),
    /// The tool's arguments do not name a change, or name an impossible one.
    #[error("{0}")]
    Invalid(String),
    /// Nothing was asked to change.
    #[error("nothing to do")]
    NothingToDo,
    /// The call was cancelled before it started, or between two changes.
    #[error("the call was cancelled")]
    Cancelled,
    /// Word's own refusal, already read as text.
    #[cfg(windows)]
    #[error("{0}")]
    Word(String),
    /// Track Changes could not be put back to its previous value.
    #[error("Track Changes could not be restored to {previous}: {source}")]
    Restore {
        /// The value the document had before the edit.
        previous: bool,
        /// Why the restoration failed.
        source: Box<OfficeError>,
    },
}
