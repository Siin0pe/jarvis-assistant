//! Reminders: set by voice, text or the HUD, kept by the core and said
//! aloud when due.
//!
//! The core stores them and rings them, Jarvis open or minimized; missed
//! ones (computer off, Jarvis closed) ring together at the next start. The
//! model creates and changes them through the core tools [`CORE_TOOLS`]
//! (`reminder.create`…), with the current date, time and time zone in its
//! context, so "demain à 9 h" or "tous les lundis" become a date and a
//! [`Repeat`].
//!
//! [`CORE_TOOLS`]: crate::plugin::CORE_TOOLS

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::ReminderId;

/// A day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Weekday {
    /// Monday.
    Mon,
    /// Tuesday.
    Tue,
    /// Wednesday.
    Wed,
    /// Thursday.
    Thu,
    /// Friday.
    Fri,
    /// Saturday.
    Sat,
    /// Sunday.
    Sun,
}

/// How a reminder repeats, at the same local time in its time zone (9:00
/// stays 9:00 across daylight saving changes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "every",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum Repeat {
    /// Every day.
    Day,
    /// Monday to Friday.
    Weekday,
    /// On the given days.
    Week {
        /// At least one day.
        days: Vec<Weekday>,
    },
    /// On a day of the month, the last day when the month is shorter.
    Month {
        /// 1 to 31.
        day: u8,
    },
    /// Every year on the same date.
    Year,
}

/// Where a reminder stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReminderState {
    /// Waiting for `dueAtMs`.
    Scheduled,
    /// Due and not yet answered: shown until "C'est fait" or "Plus tard".
    Ringing,
    /// Done; a repeating reminder never gets here, it moves to its next date.
    Done,
    /// Cancelled; for a repeating reminder, the whole series.
    Cancelled,
}

/// One reminder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Reminder {
    /// Identifier.
    pub id: ReminderId,
    /// What to remember, as said back: "appeler Paul".
    pub text: String,
    /// Next time it rings, in milliseconds since the Unix epoch. "Plus tard"
    /// moves it; for a repeating reminder, done moves it to the next date.
    pub due_at_ms: u64,
    /// IANA time zone the repetition follows, for example `Europe/Paris`.
    pub time_zone: String,
    /// How it repeats; `None` rings once.
    pub repeat: Option<Repeat>,
    /// Where it stands.
    pub state: ReminderState,
    /// `false`: a notification only, never said aloud.
    pub spoken: bool,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: u64,
    /// Last time it rang, if it did.
    pub rang_at_ms: Option<u64>,
}

/// A reminder as created or edited from the HUD, the CLI or the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ReminderDraft {
    /// What to remember.
    pub text: String,
    /// When it rings, in the future.
    pub due_at_ms: u64,
    /// IANA time zone; `None` takes the system's.
    pub time_zone: Option<String>,
    /// How it repeats.
    pub repeat: Option<Repeat>,
    /// Said aloud when due; `true` when left out.
    #[serde(default = "yes")]
    pub spoken: bool,
}

const fn yes() -> bool {
    true
}
