//! The tools' arguments from the model, parsed into types with
//! `deny_unknown_fields` before anything is changed (ADR-0007).

use rmcp::model::ErrorData;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::model::{DayName, Repeat};

/// What `reminders.create` takes.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CreateArgs {
    /// What the user asked to be reminded of.
    pub(crate) text: String,
    /// The first occurrence, as local date and time.
    pub(crate) at: String,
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

/// What `reminders.update` takes: at least one field besides `id`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct UpdateArgs {
    /// The reminder to change.
    pub(crate) id: String,
    /// A new text.
    #[serde(default)]
    pub(crate) text: Option<String>,
    /// A new first occurrence, as local date and time.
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

/// What `reminders.list` takes: nothing.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ListArgs {}

/// Parses the model's arguments into `T`, refusing unknown fields.
pub(crate) fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ErrorData> {
    serde_json::from_value(Value::Object(arguments))
        .map_err(|error| ErrorData::invalid_params(error.to_string(), None))
}
