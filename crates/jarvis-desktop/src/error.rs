//! Why the computer could not be read or changed.

use std::fmt::Display;
use std::io;

/// A command the system refused or does not have.
#[derive(Debug, thiserror::Error)]
pub enum DesktopError {
    /// This system has no way to do it here yet.
    #[error("{0} is not available on this system")]
    Unavailable(&'static str),
    /// The operating system refused, with its reason.
    #[error("{what}: {source}")]
    Io {
        /// What was being done.
        what: String,
        /// The system's reason.
        source: io::Error,
    },
    /// A system interface refused, with its own message.
    #[error("{what}: {message}")]
    System {
        /// What was being done.
        what: &'static str,
        /// The system's message.
        message: String,
    },
}

impl DesktopError {
    /// The refusal of a system interface that was doing `what`, for `map_err`.
    pub(crate) fn system<E: Display>(what: &'static str) -> impl FnOnce(E) -> Self {
        move |error| Self::System {
            what,
            message: error.to_string(),
        }
    }
}
