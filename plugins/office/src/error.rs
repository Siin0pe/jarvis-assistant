//! Why an Office operation was not done.

/// A refused or failed operation, as the model reads it.
#[expect(
    dead_code,
    reason = "`Unavailable` is built by the systems without COM, `NoDocument` and `App` by Windows alone; whichever a system does not build is dead there"
)]
#[derive(Debug, thiserror::Error)]
pub(crate) enum OfficeError {
    /// No `COM` Office on this system, or no Office at all. Built where a
    /// system can refuse an application.
    #[error("unavailable on this system: {0}")]
    Unavailable(&'static str),
    /// The application is not running: the plugin only drives open documents.
    #[error("{0} is not running")]
    NotRunning(&'static str),
    /// No open document matches the name or the path the model gave.
    #[error("no open Office document matches {0}")]
    NoDocument(String),
    /// No slide has the number the model gave.
    #[error("no slide {0} in the presentation")]
    NoSlide(i32),
    /// No sheet has the name the model gave.
    #[error("no sheet is named {0:?}")]
    NoSheet(String),
    /// A path that cannot be resolved.
    #[error("{path:?} is not a usable path: {source}")]
    Path {
        /// The path the model gave.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// A text the edit asks for is not in the document.
    #[error("{0:?} was not found in the document")]
    NotFound(String),
    /// The file is not a package the plugin can read, or its XML is not one it
    /// can read, change and write back.
    #[error("{path:?} is not a readable Office file: {reason}")]
    Document {
        /// The file the model named.
        path: String,
        /// What the package or its XML lacks.
        reason: String,
    },
    /// The file could not be read, written or renamed into place.
    #[error("{path:?} could not be changed: {source}")]
    Io {
        /// The file the model named.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// The tool's arguments do not name a change, or name an impossible one.
    #[error("{0}")]
    Invalid(String),
    /// Nothing was asked to change.
    #[error("nothing to do")]
    NothingToDo,
    /// The call was cancelled before it started, or between two changes.
    #[error("the call was cancelled")]
    Cancelled,
    /// An Office application's own refusal, already read as text.
    #[error("{app}: {message}")]
    App {
        /// The application that refused, for example `Word`.
        app: &'static str,
        /// What it refused, already read as text.
        message: String,
    },
    /// Track Changes could not be put back to its previous value.
    #[error("Track Changes could not be restored to {previous}: {source}")]
    Restore {
        /// The value the document had before the edit.
        previous: bool,
        /// Why the restoration failed.
        source: Box<OfficeError>,
    },
}

impl From<jarvis_ooxml::Error> for OfficeError {
    fn from(error: jarvis_ooxml::Error) -> Self {
        match error {
            jarvis_ooxml::Error::Path { path, source } => Self::Path { path, source },
            jarvis_ooxml::Error::Io { path, source } => Self::Io { path, source },
            jarvis_ooxml::Error::Document { path, reason } => Self::Document { path, reason },
            jarvis_ooxml::Error::Invalid(message) => Self::Invalid(message),
        }
    }
}
