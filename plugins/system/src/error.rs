//! Why a system command was not done.

use std::io;
use std::path::PathBuf;

/// A refused or failed command, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    /// This system has no way to do it here yet.
    #[error("{0} is not available on this system")]
    Unavailable(&'static str),
    /// A volume outside 0 to 100.
    #[error("the volume is a whole number from 0 to 100, not {0}")]
    BadLevel(u32),
    /// No application of the Start menu has this name; `near` holds the
    /// closest ones.
    #[error("no application is named {name:?}{}", near_list(near))]
    NoApp {
        /// The name asked for.
        name: String,
        /// The closest names, best first.
        near: Vec<String>,
    },
    /// No time zone has this name.
    #[error("{0:?} is not a time zone: give its IANA name, like \"Asia/Tokyo\"")]
    UnknownZone(String),
    /// Not an absolute path.
    #[error("{0:?} is not an absolute path")]
    NotAbsolute(String),
    /// Not a folder: a file, a link or nothing; `near` holds the folders
    /// whose name is heard the same, for the model to try again.
    #[error("{path:?} is not a folder{}", near_list(near))]
    NotAFolder {
        /// The path asked for.
        path: PathBuf,
        /// The folders heard the same, sorted.
        near: Vec<String>,
    },
    /// The system refused.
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

/// `near` as the model reads it after the error.
fn near_list(near: &[String]) -> String {
    if near.is_empty() {
        return String::new();
    }
    format!(". Closest: {}", near.join(", "))
}
