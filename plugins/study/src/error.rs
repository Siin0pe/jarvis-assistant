//! Why a study call was not done.

use serde_json::json;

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
    /// The plugin's own file, or an exercises' correction, could not be
    /// written.
    #[error("{path:?} could not be written: {source}")]
    Save {
        /// The file or folder that was not written.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// The plugin's own file is not one this build can use.
    #[error("{path:?} is not a cards file this build reads: {reason}")]
    Stored {
        /// The plugin's file.
        path: String,
        /// What is wrong with it, never its text: it holds the user's cards.
        reason: String,
    },
    /// A file whose format this plugin does not read.
    #[error("{}", unsupported(.path))]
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
    /// The arguments do not name a usable sheet, exercises or quiz.
    #[error("{0}")]
    Invalid(String),
    /// A file already stands where the correction goes.
    #[error("{}", correction_exists(.path))]
    CorrectionExists {
        /// The correction's path.
        path: String,
    },
    /// The exercises could not be written and their new correction could not
    /// be removed.
    #[error(
        "the exercises could not be written: {source}; their correction stayed at {correction:?}, which could not be removed: {removal}"
    )]
    Partial {
        /// The correction that stayed.
        correction: String,
        /// Why it could not be removed.
        removal: std::io::Error,
        /// Why the exercises could not be written.
        #[source]
        source: Box<StudyError>,
    },
    /// A document that could not be encoded in its format.
    #[error("the document could not be written as a file of its format: {0}")]
    Render(String),
    /// The call was cancelled before it changed anything.
    #[error("the call was cancelled")]
    Cancelled,
}

fn unsupported(path: &str) -> String {
    json!({ "reason": "unsupported_format", "path": path, "readFormats": ["pdf", "docx", "pptx"] })
        .to_string()
}

fn correction_exists(path: &str) -> String {
    json!({ "written": false, "reason": "correction_exists", "path": path }).to_string()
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
