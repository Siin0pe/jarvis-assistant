//! Why an agenda operation fails.

use std::io;
use std::path::PathBuf;

/// A refused or failed operation, as the model reads it. Never a password,
/// and never the text of an event the plugin could not read.
#[derive(Debug, thiserror::Error)]
pub enum AgendaError {
    /// An argument that names no usable date, time zone or address.
    #[error("{0}")]
    Invalid(String),
    /// The call asks for a `CalDAV` calendar and none is set.
    #[error(
        "no CalDAV calendar is set: the user enters its address, user name and password in Réglages, « Fonctions », Agenda"
    )]
    NoCalDav,
    /// Invitations need a `CalDAV` calendar that sends them, and the user's
    /// address as organizer.
    #[error("{0}")]
    NoInvitations(&'static str),
    /// A setting the plugin starts with cannot be used.
    #[error("the setting {key} cannot be used: {reason}")]
    Setting {
        /// The setting's key.
        key: &'static str,
        /// What is wrong with it.
        reason: String,
    },
    /// A calendar file or answer that is not iCalendar this build reads.
    #[error("{source_name} is not a calendar this build can read: {reason}")]
    Unreadable {
        /// Where it came from: a file, or the `CalDAV` server.
        source_name: String,
        /// The parser's reason, never the calendar's text.
        reason: String,
    },
    /// A file larger than a calendar this plugin reads.
    #[error("{path:?} holds more than {max} bytes, more than a calendar this plugin reads")]
    TooLarge {
        /// The file.
        path: PathBuf,
        /// The largest size read.
        max: u64,
    },
    /// The file or folder cannot be read or written.
    #[error("{path:?}: {source}")]
    Io {
        /// The file or folder the system is asked about.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
    /// The `CalDAV` server cannot be reached, or refused the request.
    #[error("the CalDAV server {0}")]
    Server(String),
    /// The system's time zone cannot be read.
    #[error("the system's time zone cannot be read: {0}")]
    NoTimeZone(String),
}
