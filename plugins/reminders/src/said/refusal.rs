//! Why a reminder is not created from the user's words, as the model reads
//! it.

use jiff::civil::{Date, DateTime, Weekday};

/// Which part of the reminder's date or time the user left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MissingWhen {
    /// The user gave no time of day and no delay in minutes or hours.
    #[error("Not created: the user gave no time. Ask the user for it, and propose none.")]
    Time,
    /// A monthly or yearly reminder has no day of the month or year.
    #[error("Not created: the user gave no day. Ask the user for it, and propose none.")]
    Day,
    /// Neither the day (for a monthly or yearly reminder) nor the time was
    /// given.
    #[error(
        "Not created: the user gave no day and no time. Ask the user for it, and propose none."
    )]
    DayAndTime,
    /// A delay is a number alone: « un minuteur de dix ».
    #[error(
        "Not created: the user gave a number alone. Ask the user whether it is minutes or hours, \
         and create nothing until they answer."
    )]
    Unit,
    /// A number alone, for a reminder: an hour of the clock, as the answer to
    /// « À quelle heure ? », or a delay.
    #[error(
        "Not created: timeSaid is a number alone. If the user gave an hour of the clock, call the \
         tool again now with \"à\" before it in timeSaid, without asking. If it is a delay, ask \
         whether it is minutes or hours."
    )]
    HourOrDelay,
    /// The time of a timer is neither a delay nor an hour.
    #[error(
        "Not created: timeSaid gives no delay that can be read. Call the tool again now with the \
         delay the user gave and its unit, such as \"10 minutes\" or \"1 h 30\"; if they gave \
         none, ask them how long."
    )]
    Unread,
}

/// Why the date the model worked out is not the day the user's words give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WrongDay {
    /// The date is not on the weekday the user said.
    #[error(
        "nothing was changed: you wrote a wrong date in \"at\": {at} is a {found:?}, the user \
         said {said:?}. The user made no mistake: work out \"at\" again from today and call the \
         tool again now, without asking."
    )]
    Weekday {
        /// The date the model gave.
        at: Date,
        /// The weekday of that date.
        found: Weekday,
        /// The weekday the user said.
        said: Weekday,
    },
    /// The user gave an hour and no day, and the date is not the next time
    /// that hour comes: the model chose the day alone.
    #[error(
        "nothing was changed: \"at\" is another day than the next time that hour comes, and \
         daySaid is empty. Call the tool again now, without asking: if the user gave a day, copy \
         their words for it in daySaid; if they gave none, \"at\" is {next}."
    )]
    NotNext {
        /// The next time the hour comes, in the reminder's time zone.
        next: DateTime,
    },
}
