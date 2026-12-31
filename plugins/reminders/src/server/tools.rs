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
    let day = || {
        json!({
            "type": "string",
            "description": "The day as a code, never a date you work out: \"today\", \"tomorrow\", \"+2\" the day after tomorrow, \"+3\" in three days, a weekday as \"thursday\", or \"2026-12-31\" only when the user gives a date. Empty when they give no day."
        })
    };
    let time = || {
        json!({
            "type": "string",
            "description": "The time: \"15:00\" for an hour of the day, or an ISO 8601 duration counted from now, as \"PT10M\" or \"PT1H30M\". Empty when the user gives none."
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
    let day_said = || {
        json!({
            "type": "string",
            "description": "The user's own words that give the day, copied exactly, for example \"demain\", \"dans trois jours\", \"tous les lundis\" or \"le premier de chaque mois\". Empty when the user gave no day: never fill it yourself."
        })
    };
    let time_said = || {
        json!({
            "type": "string",
            "description": "The user's own words that give the time of day, or a delay in minutes or hours, copied exactly, for example \"à 9 heures\", \"à midi\" or \"dans une heure\". Never add a unit the user did not say: \"dix\" stays \"dix\". A day or a number of days is not a time. Empty when the user gave no time: never fill it yourself."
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
            "Create a reminder, one time or repeating, or a timer (\"un minuteur de dix minutes\": the text is « Timer », or « Minuteur » for a French request, timeSaid is \"dix minutes\"). A timer starts now, never tomorrow; for one the user starts later, timeSaid holds that start too. Give the day in day and the time in time, as their codes: Jarvis works out the date.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "daySaid": day_said(),
                    "day": day(),
                    "timeSaid": time_said(),
                    "time": time(),
                    "text": text(),
                    "timeZone": time_zone(),
                    "repeat": repeat(),
                    "days": days()
                },
                "required": ["daySaid", "day", "timeSaid", "time", "text"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            LIST,
            "List the reminders, with each one's next occurrence in the user's local time.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "text": {
                        "type": "string",
                        "description": "A word of the reminder the user asks about, for example `minuteur`. Omit for all."
                    },
                    "from": {
                        "type": "string",
                        "description": "The day the user asks about, or the first of several: `today`, `tomorrow`, `+3` in three days, a weekday as `monday`, or a date as `2026-12-31`. Omit when they name no day."
                    },
                    "to": {
                        "type": "string",
                        "description": "The last day, written as `from`, when the user asks about several days or until a day. Omit for one day."
                    }
                },
                "additionalProperties": false
            }),
        ),
        Tool::new(
            UPDATE,
            "Change a reminder's text, date, time zone or repeat. A new date or repeat starts it anew. To change how long a timer lasts (\"mets plutôt cinq minutes\"), call this with timeSaid, never cancel it to create another: it then counts from now. To add or remove time, timeSaid holds those words (\"rajoute 5 minutes\"). For a new day or hour, write day, time or both: what you leave empty is kept.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "id": id(),
                    "daySaid": day_said(),
                    "day": day(),
                    "timeSaid": time_said(),
                    "time": time(),
                    "text": text(),
                    "timeZone": time_zone(),
                    "repeat": repeat(),
                    "days": days()
                },
                "required": ["id", "daySaid", "day", "timeSaid", "time"],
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
            "Delete a reminder and its whole series. When several reminders exist and the user did not say which one, ask which one instead.",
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
mod tests {
    use super::list;
    use crate::names::{CANCEL, CREATE, RemindersTool, SNOOZE};

    #[test]
    fn the_tools_served_are_every_name_in_order() {
        let served: Vec<String> = list().into_iter().map(|tool| tool.name.into()).collect();
        let named: Vec<&str> = RemindersTool::ALL.iter().map(RemindersTool::name).collect();
        assert_eq!(served, named);
    }

    /// Without it, « Annule-le » with two reminders cancelled the first one
    /// (JAR-513). Measured on the tools bench: measure again before changing it.
    #[test]
    fn cancel_asks_which_reminder_when_the_user_did_not_say() {
        let tools = list();
        let cancel = tools.iter().find(|tool| tool.name == CANCEL).unwrap();
        assert_eq!(
            cancel.description.as_deref(),
            Some(
                "Delete a reminder and its whole series. When several reminders exist and the \
                 user did not say which one, ask which one instead."
            )
        );
    }

    /// « Un minuteur de dix minutes » postponed tomorrow's reminder: the
    /// description of `reminders.create` names the timer. Saying it in
    /// `reminders.snooze` too made « rappelle-le-moi dans un quart d'heure »
    /// create a second reminder (JAR-526). Measured on the tools bench:
    /// measure again before changing it.
    #[test]
    fn a_timer_is_named_by_create_and_not_by_snooze() {
        let tools = list();
        let said = |name| {
            let tool = tools.iter().find(|tool| tool.name == name).unwrap();
            tool.description.as_deref().unwrap_or_default()
        };
        assert!(said(CREATE).contains("un minuteur de dix minutes"));
        assert_eq!(
            said(SNOOZE),
            "Postpone a ringing reminder by a number of minutes. To answer a reminder that just \
             rang, call reminders.list first to find its id."
        );
    }

    #[test]
    fn create_requires_day_said_and_time_said_first_with_measured_descriptions() {
        let create = list()
            .into_iter()
            .find(|tool| tool.name.as_ref() == CREATE)
            .expect("reminders.create");
        assert_eq!(
            create.description.as_deref(),
            Some(
                "Create a reminder, one time or repeating, or a timer (\"un minuteur de dix minutes\": the text is « Timer », or « Minuteur » for a French request, timeSaid is \"dix minutes\"). A timer starts now, never tomorrow; for one the user starts later, timeSaid holds that start too. Give the day in day and the time in time, as their codes: Jarvis works out the date."
            )
        );
        let properties = create.input_schema["properties"]
            .as_object()
            .expect("properties object");
        assert_eq!(
            properties["daySaid"]["description"].as_str(),
            Some(
                "The user's own words that give the day, copied exactly, for example \"demain\", \"dans trois jours\", \"tous les lundis\" or \"le premier de chaque mois\". Empty when the user gave no day: never fill it yourself."
            )
        );
        assert_eq!(
            properties["timeSaid"]["description"].as_str(),
            Some(
                "The user's own words that give the time of day, or a delay in minutes or hours, copied exactly, for example \"à 9 heures\", \"à midi\" or \"dans une heure\". Never add a unit the user did not say: \"dix\" stays \"dix\". A day or a number of days is not a time. Empty when the user gave no time: never fill it yourself."
            )
        );
        let required: Vec<&str> = create.input_schema["required"]
            .as_array()
            .expect("required array")
            .iter()
            .map(|value| value.as_str().expect("string"))
            .collect();
        assert_eq!(required, ["daySaid", "day", "timeSaid", "time", "text"]);
        assert!(!properties.contains_key("at"));
    }
}
