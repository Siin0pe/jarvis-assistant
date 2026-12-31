//! Why a reminder operation was not done.

use std::io;
use std::path::PathBuf;

use crate::said::{MissingWhen, WrongDay};

/// A refused or failed operation, as the model reads it.
#[derive(Debug, thiserror::Error)]
pub enum RemindersError {
    /// The model called `reminders.create` without a day or time the user
    /// actually gave (`daySaid`, `timeSaid`).
    #[error(transparent)]
    Missing(#[from] MissingWhen),
    /// The words of a change give no delay to count: the reminder stays as it
    /// was.
    #[error("nothing was changed: {}", .0.reason())]
    Unchanged(MissingWhen),
    /// The words of a change add time to a timer or take some off, and do not
    /// say how much: counted from now, they would replace its whole duration.
    #[error(
        "nothing was changed: timeSaid adds or removes time, and does not say clearly how much. \
         If the user gave a number, call the tool again now with timeSaid \"rajoute 5 minutes\" or \
         \"enlève 5 minutes\", with their number and no daySaid. If they gave a new day or a new hour, write them in \
         \"day\" and \"time\" and leave timeSaid empty. If they gave no number, ask them how much."
    )]
    Relative,
    /// The same time added or taken off the same reminder twice for one
    /// request: it would count twice.
    #[error(
        "nothing was changed: you already made this same change in this turn, and its result is \
         above. Do not add the time again: answer the user from that result."
    )]
    AlreadyAdded,
    /// Time added to a reminder that repeats: it may be for the next time or
    /// for all of them.
    #[error(
        "nothing was changed: this reminder repeats. Ask the user, in one short sentence, at what \
         hour it should ring from now on."
    )]
    Repeats,
    /// More time taken off than what is left before the reminder rings.
    #[error(
        "nothing was changed: there is less time left than what the user takes off. Tell the user \
         so, and ask what they want."
    )]
    NothingLeft,
    /// A timer that has rung is changed: the model took it for the one that
    /// runs (JAR-526).
    #[error(
        "nothing was changed: this timer has already rung. Call reminders.list: if another timer \
         is still to come, change that one instead. If none is, and the user wants this one to \
         ring again, call reminders.snooze with the minutes they gave."
    )]
    Rung,
    /// A timer or a one-time reminder still to come is postponed: counted from
    /// now, it would ring earlier (JAR-526, JAR-660).
    #[error(
        "nothing was changed: this has not rung yet. To add time, call reminders.update with \
         the same id and timeSaid \"rajoute 5 minutes\", with the number the user gave. If they \
         gave none, ask them how many minutes."
    )]
    NotRung,
    /// A change brings a reminder to an earlier day, and no day was said: the
    /// model wrote today's date for « décale-le à 10 heures » (JAR-660).
    #[error(
        "nothing was changed: this reminder is on {0} and daySaid names no other day. Call the \
         tool again now, without asking: with \"day\" empty if the user gave only an hour, or with \
         the day they said in daySaid and \"day\"."
    )]
    EarlierDay(jiff::civil::Date),
    /// The user's words ask for a repeat, and the call gives none.
    #[error(
        "nothing was changed: the user asked for a reminder that comes back, and \"repeat\" is \
         missing. Call the tool again now, without asking, with repeat, and days for chosen \
         weekdays."
    )]
    NoRepeat,
    /// A change gives the user's words and no date: only a timer is counted
    /// from them.
    #[error(
        "nothing was changed: the new date is missing. Write \"day\" and \"time\" from the \
         user's words and call the tool again now, without asking."
    )]
    NoNewDate,
    /// An argument that names no usable date or time zone.
    #[error("{0}")]
    Invalid(String),
    /// A one-time reminder whose moment has passed: it would never ring as
    /// asked. The model gives a wrong year now and then; told that the mistake
    /// is its own, it calls again with the right date (11 of 12, against 1 of
    /// 12 when only told the date is past).
    #[error(
        "nothing was changed: you wrote a wrong \"day\" or \"time\": {at} is past, today is \
         {now}. The user made no mistake: write them again and call the tool again now, without \
         asking."
    )]
    Past {
        /// The moment asked for, in the reminder's time zone.
        at: String,
        /// The present, in the same time zone.
        now: String,
    },
    /// The date of a one-time reminder is not the day the user's words give.
    #[error(transparent)]
    WrongDay(#[from] WrongDay),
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
