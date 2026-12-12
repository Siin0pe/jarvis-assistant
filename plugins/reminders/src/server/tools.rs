//! The tool list the model reads.

use rmcp::model::Tool;
use serde_json::json;

use crate::names::{CANCEL, CREATE, DONE, LIST, SNOOZE, UPDATE};

/// The plugin's tools, with the schemas the model reads.
#[expect(
    clippy::too_many_lines,
    reason = "one tool list reads better in one piece"
)]
pub(crate) fn list() -> Vec<Tool> {
    let id = || {
        json!({
            "type": "string",
            "description": "A reminder's id, as reminders.list gives it."
        })
    };
    let text = || {
        json!({
            "type": "string",
            "description": "What the user asked to be reminded of."
        })
    };
    let at = || {
        json!({
            "type": "string",
            "description": "The first occurrence as local date and time, for example 2026-12-10T09:00."
        })
    };
    let time_zone = || {
        json!({
            "type": "string",
            "description": "An IANA time zone, for example Europe/Paris; the system's when left out."
        })
    };
    let repeat = || {
        json!({
            "type": "string",
            "enum": ["once", "daily", "weekdays", "weekly", "monthly", "yearly"],
            "description": "once (default), daily, weekdays (Monday to Friday), weekly (with days), monthly (the same day, or the month's last day when shorter) or yearly (the same date)."
        })
    };
    let days = || {
        json!({
            "type": "array",
            "items": {
                "type": "string",
                "enum": ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
            },
            "description": "The weekdays of a weekly repeat; the start's own when left out."
        })
    };
    let minutes = || {
        json!({
            "type": "integer",
            "minimum": 1,
            "description": "How many minutes to wait; 10 when left out."
        })
    };
    vec![
        Tool::new(
            CREATE,
            "Create a reminder, one time or repeating. The user's request gives the date: compute it from the current date and time zone in the system prompt.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "text": text(),
                    "at": at(),
                    "timeZone": time_zone(),
                    "repeat": repeat(),
                    "days": days()
                },
                "required": ["text", "at"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            LIST,
            "List the reminders, with each one's next occurrence in the user's local time.",
            rmcp::object!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
        Tool::new(
            UPDATE,
            "Change a reminder's text, date, time zone or repeat. A new date or repeat starts it anew.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "id": id(),
                    "text": text(),
                    "at": at(),
                    "timeZone": time_zone(),
                    "repeat": repeat(),
                    "days": days()
                },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            DONE,
            "Mark a reminder as done: a one-time reminder goes, a repeating one keeps its next occurrence. To answer a reminder that just rang, call reminders.list first to find its id.",
            rmcp::object!({
                "type": "object",
                "properties": { "id": id() },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            SNOOZE,
            "Postpone a ringing reminder by a number of minutes. To answer a reminder that just rang, call reminders.list first to find its id.",
            rmcp::object!({
                "type": "object",
                "properties": { "id": id(), "minutes": minutes() },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            CANCEL,
            "Delete a reminder and its whole series.",
            rmcp::object!({
                "type": "object",
                "properties": { "id": id() },
                "required": ["id"],
                "additionalProperties": false
            }),
        ),
    ]
}

#[cfg(test)]
mod order_tests {
    use super::list;
    use crate::names::RemindersTool;

    #[test]
    fn the_tools_served_are_every_name_in_order() {
        let served: Vec<String> = list().into_iter().map(|tool| tool.name.into()).collect();
        let named: Vec<&str> = RemindersTool::ALL.iter().map(RemindersTool::name).collect();
        assert_eq!(served, named);
    }
}
