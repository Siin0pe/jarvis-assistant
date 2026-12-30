//! Why a system command was not done.

use std::path::PathBuf;

use jarvis_desktop::DesktopError;

/// A refused or failed command, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    /// A calculation written wrong, or without a result.
    #[error(
        "your expression was not worked out: {0}. Call again with a corrected one, without \
         asking the user; if it has no result, say so and never give one from memory"
    )]
    Calculation(String),
    /// Not a time of day, nor a time that passes, in hours and minutes.
    #[error("{0:?} is not hours and minutes: write it like \"06:30\"")]
    BadTime(String),
    /// A start or an end asked, with no time it lasts: the user gave both.
    #[error(
        "\"lasts\" is missing: when the user gives a start and an end, call system.duration \
         with \"start\" and \"end\""
    )]
    NoLasts,
    /// The system did not give its disks, memory or programs.
    #[error("the computer could not be read: {0}")]
    Reading(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The computer refused, or has no way to do it.
    #[error(transparent)]
    Desktop(#[from] DesktopError),
    /// The window to close has a dialog of its own open: it was sent nothing.
    #[error(
        "Nothing was sent: the window has a dialog of its own open. Answer it, then ask to close \
         the window again."
    )]
    DialogOpen,
    /// A volume outside 0 to 100.
    #[error("the volume is a whole number from 0 to 100, not {0}")]
    BadLevel(u32),
    /// No application of the system's menu has this name.
    #[error("no application is named {name:?}. The applications are: {}", apps.join(", "))]
    NoApp {
        /// The name asked for.
        name: String,
        /// The name of every application of the menu, sorted.
        apps: Vec<String>,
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
    /// A window identifier that is invalid, no longer open, or Jarvis's own.
    #[error(
        "this window is not among the open windows: call system.programs again to read the \
         current list"
    )]
    UnknownWindow,
}

/// `near` as the model reads it after the error.
fn near_list(near: &[String]) -> String {
    if near.is_empty() {
        return String::new();
    }
    format!(". Closest: {}", near.join(", "))
}
