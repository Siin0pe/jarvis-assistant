//! Why a study call was not done.

/// A refused or failed study operation, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum StudyError {
    /// A path that cannot be resolved.
    #[error("{path:?} is not a usable path: {source}")]
    Path {
        /// The path the model gave.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// A file that could not be read.
    #[error("{path:?} could not be read: {source}")]
    Io {
        /// The file the model named.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// A file whose format this plugin does not read.
    #[error("{path:?} is not a course file this plugin reads: use a .pdf, .docx or .pptx file")]
    Unsupported {
        /// The file the model named.
        path: String,
    },
    /// A course file that could not be read as one.
    #[error("{path:?} could not be read as a course: {reason}")]
    Source {
        /// The file the model named.
        path: String,
        /// What the file's format or a page lacks.
        reason: String,
    },
    /// The arguments do not name a usable sheet.
    #[error("{0}")]
    Invalid(String),
    /// The call was cancelled before it changed anything.
    #[error("the call was cancelled")]
    Cancelled,
}

impl From<jarvis_ooxml::Error> for StudyError {
    fn from(error: jarvis_ooxml::Error) -> Self {
        match error {
            jarvis_ooxml::Error::Path { path, source } => Self::Path { path, source },
            jarvis_ooxml::Error::Io { path, source } => Self::Io { path, source },
            jarvis_ooxml::Error::Document { path, reason } => Self::Source { path, reason },
            jarvis_ooxml::Error::Invalid(message) => Self::Invalid(message),
        }
    }
}
