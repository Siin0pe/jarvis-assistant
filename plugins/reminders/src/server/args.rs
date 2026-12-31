//! The tools' arguments from the model, parsed into types with
//! `deny_unknown_fields` before anything is changed (ADR-0007).

use serde::Deserialize;

use crate::model::{DayName, Repeat};
use crate::said::{SaidDay, SaidTime, SaidWhen};

/// What `reminders.create` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateArgs {
    /// The user's own words that give the day; absent when the reminders
    /// window creates a reminder directly.
    #[serde(default)]
    pub(crate) day_said: Option<SaidDay>,
    /// The user's own words that give the time or delay; absent when the
    /// reminders window creates a reminder directly.
    #[serde(default)]
    pub(crate) time_said: Option<SaidTime>,
    /// The day, as a code (`day_code`).
    #[serde(default)]
    pub(crate) day: String,
    /// The hour (`15:00`) or a duration from now (`PT10M`).
    #[serde(default)]
    pub(crate) time: String,
    /// What the user asked to be reminded of.
    pub(crate) text: String,
    /// The first occurrence, as local date and time: the reminders window
    /// writes it, the model gives `day` and `time`.
    #[serde(default)]
    pub(crate) at: Option<String>,
    /// Its IANA time zone; the system's when left out.
    #[serde(default)]
    pub(crate) time_zone: Option<String>,
    /// How it comes back; once when left out.
    #[serde(default)]
    pub(crate) repeat: Repeat,
    /// The weekdays of a weekly repeat.
    #[serde(default)]
    pub(crate) days: Vec<DayName>,
}

impl CreateArgs {
    /// The day and time words the caller supplied, for validation before
    /// anything is created.
    pub(crate) fn said(&self) -> SaidWhen<'_> {
        SaidWhen::new(self.day_said.as_ref(), self.time_said.as_ref())
    }
}

/// What `reminders.update` takes: at least one field besides `id`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UpdateArgs {
    /// The reminder to change.
    pub(crate) id: String,
    /// The user's own words that give the new day.
    #[serde(default)]
    pub(crate) day_said: Option<SaidDay>,
    /// The user's own words that give the new time or delay.
    #[serde(default)]
    pub(crate) time_said: Option<SaidTime>,
    /// The new day, as a code (`day_code`); empty keeps it.
    #[serde(default)]
    pub(crate) day: String,
    /// The new hour or a duration from now; empty keeps it.
    #[serde(default)]
    pub(crate) time: String,
    /// A new text.
    #[serde(default)]
    pub(crate) text: Option<String>,
    /// A new first occurrence, as local date and time, from the window.
    #[serde(default)]
    pub(crate) at: Option<String>,
    /// A new IANA time zone.
    #[serde(default)]
    pub(crate) time_zone: Option<String>,
    /// A new repeat.
    #[serde(default)]
    pub(crate) repeat: Option<Repeat>,
    /// New weekdays, for a weekly repeat.
    #[serde(default)]
    pub(crate) days: Option<Vec<DayName>>,
}

impl UpdateArgs {
    /// The day and time words that hold something: a change leaves them empty
    /// when it keeps the date or only moves the day.
    pub(crate) fn said(&self) -> SaidWhen<'_> {
        SaidWhen::new(
            self.day_said.as_ref().filter(|day| !day.is_empty()),
            self.time_said.as_ref().filter(|time| !time.is_empty()),
        )
    }
}

/// What `reminders.done` and `reminders.cancel` take.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct IdArgs {
    /// The reminder.
    pub(crate) id: String,
}

/// What `reminders.snooze` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SnoozeArgs {
    /// The reminder.
    pub(crate) id: String,
    /// How long to wait; ten minutes when left out, the notice's « Plus
    /// tard ».
    #[serde(default)]
    pub(crate) minutes: Option<u32>,
}

/// What `reminders.list` takes: nothing, for every reminder.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ListArgs {
    /// A word of the reminders asked about.
    #[serde(default)]
    pub(crate) text: Option<String>,
    /// The day asked about, or the first of several (`Period::said`).
    #[serde(default)]
    pub(crate) from: Option<String>,
    /// The last day asked about.
    #[serde(default)]
    pub(crate) to: Option<String>,
}
