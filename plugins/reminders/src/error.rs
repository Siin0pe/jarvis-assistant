//! Why a reminder operation was not done.

use std::io;
use std::path::PathBuf;

/// A refused or failed operation, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum RemindersError {
    /// `reminders.create` gives no `time`.
    #[error("not created: no time was given")]
    NoTime,
    /// A monthly or yearly reminder gives no `day`.
    #[error("not created: no day was given")]
    NoDay,
    /// A monthly or yearly reminder gives neither.
    #[error("not created: no day and no time were given")]
    NoDayNorTime,
    /// Time added to a reminder that repeats: it may be for the next time or
    /// for all of them.
    #[error(
        "nothing was changed: this reminder repeats, and time is added to or taken off a \
         one-time reminder only"
    )]
    Repeats,
    /// More time taken off than what is left before the reminder rings.
    #[error("nothing was changed: less time is left than what is taken off")]
    NothingLeft,
    /// Time added to a reminder that has rung.
    #[error("nothing was changed: this has already rung")]
    Rung,
    /// A timer or a one-time reminder still to come is postponed: counted from
    /// now, it would ring earlier (JAR-526, JAR-660).
    #[error(
        "nothing was changed: this has not rung yet, and postponing counts from now; time can \
         still be added to its end"
    )]
    NotRung,
    /// An argument that names no usable date or time zone.
    #[error("{0}")]
    Invalid(String),
    /// A one-time reminder whose moment has passed: it would never ring as
    /// asked.
    #[error("nothing was changed: \"day\" and \"time\" give {at}, which is past; it is now {now}")]
    Past {
        /// The moment asked for, in the reminder's time zone.
        at: String,
        /// The present, in the same time zone.
        now: String,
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
