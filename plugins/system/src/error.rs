//! Why a system command was not done.

use std::path::PathBuf;

use jarvis_desktop::DesktopError;
use serde_json::json;

/// A refused or failed command, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    /// A calculation written wrong, or without a result.
    #[error("{}", not_calculated(.0))]
    Calculation(String),
    /// Not a time of day, nor a time that passes, in hours and minutes.
    #[error("{}", not_a_time(.0))]
    BadTime(String),
    /// Not a date, nor a time in days or longer to add to one.
    #[error("{}", not_a_date(.0))]
    BadDate(String),
    /// A date and a duration to add: one is asked.
    #[error("{}", date_or_add())]
    DateOrAdd,
    /// A start or an end asked, with no time it lasts: the user gave both.
    #[error("{}", no_lasts())]
    NoLasts,
    /// The system did not give its disks, memory or programs.
    #[error("the computer could not be read: {0}")]
    Reading(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The computer refused, or has no way to do it.
    #[error(transparent)]
    Desktop(#[from] DesktopError),
    /// The window to close has a dialog of its own open: it was sent nothing.
    #[error("{}", dialog_open())]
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
    #[error("{}", unknown_zone(.0))]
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
    #[error("{}", unknown_window())]
    UnknownWindow,
}

fn not_calculated(detail: &str) -> String {
    json!({ "reason": "not_calculated", "detail": detail }).to_string()
}

fn not_a_time(given: &str) -> String {
    json!({ "reason": "not_a_time", "given": given, "format": "HH:MM" }).to_string()
}

fn not_a_date(given: &str) -> String {
    json!({ "reason": "not_a_date", "given": given, "format": "YYYY-MM-DD, or P45D to add" })
        .to_string()
}

fn date_or_add() -> String {
    json!({ "reason": "one_argument_of", "arguments": ["date", "add"] }).to_string()
}

fn no_lasts() -> String {
    json!({ "reason": "missing_argument", "missing": "lasts" }).to_string()
}

fn dialog_open() -> String {
    json!({ "sent": false, "reason": "the window has a dialog of its own open" }).to_string()
}

fn unknown_zone(given: &str) -> String {
    json!({ "reason": "unknown_time_zone", "given": given, "format": "IANA name" }).to_string()
}

fn unknown_window() -> String {
    json!({ "reason": "not among the open windows" }).to_string()
}

/// `near` as the model reads it after the error.
fn near_list(near: &[String]) -> String {
    if near.is_empty() {
        return String::new();
    }
    format!(". Closest: {}", near.join(", "))
}
