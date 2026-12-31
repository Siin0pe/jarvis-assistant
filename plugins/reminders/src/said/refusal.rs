//! Why a reminder is not created from the user's words, as the model reads
//! it.

use std::fmt;

use jiff::civil::{Date, DateTime, Weekday};

/// Which part of the reminder's date or time the user left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingWhen {
    /// The user gave no time of day and no delay in minutes or hours.
    Time,
    /// A monthly or yearly reminder has no day of the month or year.
    Day,
    /// Neither the day (for a monthly or yearly reminder) nor the time was
    /// given.
    DayAndTime,
    /// A delay is a number alone: « un minuteur de dix ».
    Unit,
    /// A number alone, for a reminder: an hour of the clock, as the answer to
    /// « À quelle heure ? », or a delay.
    HourOrDelay,
    /// The user gave a length that cannot be read: « quelques minutes ». The
    /// date the model wrote is never kept for it: it set twenty minutes for
    /// « une dizaine de minutes ».
    Unread,
    /// The time of a timer is neither a length nor an hour.
    NoLength,
    /// A length for another day or part of the day, with no hour.
    NoStart,
}

impl MissingWhen {
    /// What is missing and what to do, without saying what was not done: a
    /// creation and a change begin differently.
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::Time => "the user gave no time. Ask the user for it, and propose none.",
            Self::Day => "the user gave no day. Ask the user for it, and propose none.",
            Self::DayAndTime => {
                "the user gave no day and no time. Ask the user for it, and propose none."
            }
            Self::Unit => {
                "the user gave a number alone. Ask the user whether it is minutes or hours, \
                 and create or change nothing until they answer."
            }
            Self::HourOrDelay => {
                "timeSaid is a number alone. If the user gave an hour of the clock, call the \
                 tool again now with \"à\" before it in timeSaid, without asking. If it is a \
                 delay, ask whether it is minutes or hours."
            }
            Self::Unread => {
                "the length the user gave is not a single clear one. Ask them now, in one short \
                 sentence, how many minutes or hours they want, and write only that question. \
                 Never choose a length yourself, and never say that the unit is missing."
            }
            Self::NoLength => {
                "timeSaid gives no length for the timer. If the user gave one, call the tool \
                 again now with their exact words; if they gave none, ask them how long, and \
                 propose none."
            }
            Self::NoStart => {
                "the user gave a length for another moment than now, and no hour. Ask the user \
                 at what hour it must ring, and propose none."
            }
        }
    }
}

/// The refusal of a creation.
impl fmt::Display for MissingWhen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Not created: {}", self.reason())
    }
}

impl std::error::Error for MissingWhen {}

/// Why the date the model worked out is not the day the user's words give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WrongDay {
    /// The date is not on the weekday the user said.
    #[error(
        "nothing was changed: you wrote a wrong \"day\": {at} is a {found:?}, the user said \
         {said:?}. The user made no mistake: call the tool again now, without asking. The \
         next {said:?} is {next}."
    )]
    Weekday {
        /// The date the model gave.
        at: Date,
        /// The weekday of that date.
        found: Weekday,
        /// The weekday the user said.
        said: Weekday,
        /// The next time that weekday comes at that hour.
        next: Date,
    },
    /// The day the user said, counted by the plugin, has passed: « hier ».
    #[error(
        "nothing was changed: the day in daySaid, at that hour, is over. If you wrote a year the \
         user did not say, call the tool again now without it. Otherwise tell the user that the \
         moment they gave has passed, and ask when they want it."
    )]
    Over,
    /// The date is on a past day and `daySaid` is empty: the model left out the
    /// day the user said, « le 3 janvier », and wrote this year.
    #[error(
        "nothing was changed: {at} is past, and daySaid is empty. Do not ask the user. \
         Read their request again: if it says a day (« le 3 janvier », « demain »), call the tool \
         again now with these words in daySaid, and the date is counted from them. If it says no \
         day, leave \"day\" empty: the reminder is then for {next}."
    )]
    LeftOut {
        /// The day the model gave.
        at: Date,
        /// The next time the hour comes, in the reminder's time zone.
        next: DateTime,
    },
    /// The user gave an hour and no day, and the date is not the next time
    /// that hour comes: the model chose the day alone.
    #[error(
        "nothing was changed: \"day\" is another day than the next time that hour comes, and \
         daySaid is empty. Call the tool again now, without asking: if the user gave a day, copy \
         their words for it in daySaid; if they gave none, leave \"day\" empty: the reminder is \
         then for {next}."
    )]
    NotNext {
        /// The next time the hour comes, in the reminder's time zone.
        next: DateTime,
    },
}
