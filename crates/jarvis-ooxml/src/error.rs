//! Why an OOXML package or a Word document was not read or written.

/// A refused or failed OOXML operation, as the caller reads it.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A path that cannot be resolved.
    #[error("{path:?} is not a usable path: {source}")]
    Path {
        /// The path the caller gave.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// A file that could not be read or written.
    #[error("{path:?} could not be read or written: {source}")]
    Io {
        /// The file the caller named.
        path: String,
        /// The system's reason.
        source: std::io::Error,
    },
    /// A file that is not a package this crate can read, or whose XML cannot
    /// be read or written.
    #[error("{path:?} is not a readable OOXML file: {reason}")]
    Document {
        /// The file the caller named.
        path: String,
        /// What the package or its XML lacks.
        reason: String,
    },
    /// A value the caller gave that does not name a document.
    #[error("{0}")]
    Invalid(String),
}
