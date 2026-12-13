//! The tools' arguments from the model, parsed into types with
//! `deny_unknown_fields` before anything is read or written (ADR-0007).

use serde::Deserialize;

/// Which calendar a new event goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CalendarArg {
    /// The plugin's own agenda.
    Local,
    /// The `CalDAV` calendar of the settings.
    Caldav,
}

/// What `agenda.list` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ListArgs {
    /// The start of the period, local date and time.
    pub(crate) from: String,
    /// Its end.
    pub(crate) to: String,
    /// The IANA zone the dates are read on; the system's when left out.
    #[serde(default)]
    pub(crate) time_zone: Option<String>,
}

/// What `agenda.create` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateArgs {
    /// The event's title.
    pub(crate) title: String,
    /// When it starts, local date and time.
    pub(crate) start: String,
    /// When it ends; `minutes` after the start when left out.
    #[serde(default)]
    pub(crate) end: Option<String>,
    /// How long it lasts, when `end` is left out.
    #[serde(default)]
    pub(crate) minutes: Option<u32>,
    /// The IANA zone the dates are read on; the system's when left out.
    #[serde(default)]
    pub(crate) time_zone: Option<String>,
    /// Where it takes place.
    #[serde(default)]
    pub(crate) location: Option<String>,
    /// What it is about.
    #[serde(default)]
    pub(crate) description: Option<String>,
    /// The mail addresses of the people invited.
    #[serde(default)]
    pub(crate) attendees: Vec<String>,
    /// The calendar it goes to.
    #[serde(default)]
    pub(crate) calendar: Option<CalendarArg>,
}

/// What `agenda.free_slots` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FreeSlotsArgs {
    /// The start of the period searched, local date and time.
    pub(crate) from: String,
    /// Its end.
    pub(crate) to: String,
    /// The length a free period must have, in minutes.
    pub(crate) minutes: u32,
    /// The start of the working day, `08:00` when left out.
    #[serde(default)]
    pub(crate) day_start: Option<String>,
    /// Its end, `17:00` when left out.
    #[serde(default)]
    pub(crate) day_end: Option<String>,
    /// Whether Saturday and Sunday count.
    #[serde(default)]
    pub(crate) weekends: bool,
    /// The IANA zone the dates are read on; the system's when left out.
    #[serde(default)]
    pub(crate) time_zone: Option<String>,
}

/// What `agenda.import` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ImportArgs {
    /// The `.ics` file, canonical: the permission gate checked it.
    pub(crate) path: String,
}
