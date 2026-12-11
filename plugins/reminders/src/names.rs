//! The tools' names, shared by the MCP face, the manifest's order and the
//! notice's buttons: each written once, in the enum (JAR-312).

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum RemindersTool {
    #[serde(rename = "reminders.create")]
    Create,
    #[serde(rename = "reminders.list")]
    List,
    #[serde(rename = "reminders.update")]
    Update,
    #[serde(rename = "reminders.done")]
    Done,
    #[serde(rename = "reminders.snooze")]
    Snooze,
    #[serde(rename = "reminders.cancel")]
    Cancel,
}

/// `reminders.create`.
pub(crate) const CREATE: &str = RemindersTool::Create.name();
/// `reminders.list`.
pub(crate) const LIST: &str = RemindersTool::List.name();
/// `reminders.update`.
pub(crate) const UPDATE: &str = RemindersTool::Update.name();
/// `reminders.done`.
pub(crate) const DONE: &str = RemindersTool::Done.name();
/// `reminders.snooze`.
pub(crate) const SNOOZE: &str = RemindersTool::Snooze.name();
/// `reminders.cancel`.
pub(crate) const CANCEL: &str = RemindersTool::Cancel.name();
