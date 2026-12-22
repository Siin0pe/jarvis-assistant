//! Why a reminder operation was not done.

use std::io;
use std::path::PathBuf;

use jiff::civil::{Date, Weekday};

use crate::said::MissingWhen;

/// A refused or failed operation, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum RemindersError {
    /// The model called `reminders.create` without a day or time the user
    /// actually gave (`daySaid`, `timeSaid`).
    #[error(transparent)]
    Missing(#[from] MissingWhen),
    /// An argument that names no usable date or time zone.
    #[error("{0}")]
    Invalid(String),
    /// A one-time reminder whose moment has passed: it would never ring as
    /// asked. The model gives a wrong year now and then; told that the mistake
    /// is its own, it calls again with the right date (11 of 12, against 1 of
    /// 12 when only told the date is past).
    #[error(
        "nothing was changed: you wrote a wrong date in \"at\": {at} is past, today is {now}. \
         The user made no mistake: work out \"at\" again from today and call the tool again now, \
         without asking."
    )]
    Past {
        /// The moment asked for, in the reminder's time zone.
        at: String,
        /// The present, in the same time zone.
        now: String,
    },
    /// The date of a one-time reminder is not on the weekday the user said:
    /// the model worked it out wrong.
    #[error(
        "nothing was changed: you wrote a wrong date in \"at\": {at} is a {found:?}, the user \
         said {said:?}. The user made no mistake: work out \"at\" again from today and call the \
         tool again now, without asking."
    )]
    WrongWeekday {
        /// The date the model gave.
        at: Date,
        /// The weekday of that date.
        found: Weekday,
        /// The weekday the user said.
        said: Weekday,
    },
    /// The text is empty or longer than the notice can carry.
    #[error("the reminder's text must hold 1 to {max} characters")]
    BadText {
        /// The longest text a reminder may hold.
        max: usize,
    },
    /// No reminder has the id the call names.
    #[error("no reminder has the id {0:?}")]
    Unknown(String),
    /// The reminders file is not one this build can read.
    #[error("{path:?} is not a readable reminders file: {kind:?} at line {line}, column {column}")]
    Unreadable {
        /// The file the plugin read.
        path: PathBuf,
        /// The kind of JSON error, never the text that failed: it may hold
        /// the user's own words. `serde_json`'s own category, not a copy.
        kind: serde_json::error::Category,
        /// The line the error starts at.
        line: usize,
        /// The column the error starts at.
        column: usize,
    },
    /// A reminders file of another version.
    #[error("{path:?} has reminders version {found}, and this build reads version {expected}")]
    Version {
        /// The file the plugin read.
        path: PathBuf,
        /// The version it holds.
        found: u32,
        /// The version this build writes.
        expected: u32,
    },
    /// A stored reminder this build cannot use.
    #[error("{path:?} holds a reminder this build cannot use: {reason}")]
    Stored {
        /// The file the plugin read.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// The file cannot be read or written.
    #[error("{path:?}: {source}")]
    Io {
        /// The file or folder the system was asked about.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
    /// The change is in memory but could not be written: it is lost when
    /// Jarvis stops.
    #[error(
        "the change was applied but could not be saved ({path:?}: {source}); it is lost when Jarvis stops"
    )]
    Save {
        /// The reminders file.
        path: PathBuf,
        /// The system's reason.
        source: io::Error,
    },
    /// A time-zone or time computation that cannot be represented.
    #[error("the date cannot be used: {0}")]
    Time(String),
    /// The system's time zone cannot be read.
    #[error("the system's time zone cannot be read: {0}")]
    NoTimeZone(String),
}
