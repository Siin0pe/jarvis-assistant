//! The MCP face: the notice a reminder rings, the arguments it takes, and the
//! notification it sends.

use serde_json::{Value, json};

use super::*;

fn arguments(value: &Value) -> Map<String, Value> {
    value.as_object().expect("an object").clone()
}

#[test]
fn the_arguments_take_the_models_camel_case_and_refuse_another_field() {
    let created: CreateArgs = parse_json_object(arguments(&json!({
        "text": "appeler Paul",
        "at": "2026-12-10T09:00",
        "timeZone": "Europe/Paris",
        "repeat": "weekly",
        "days": ["monday", "friday"]
    })))
    .expect("parsed");
    assert_eq!(created.time_zone.as_deref(), Some("Europe/Paris"));
    assert_eq!(
        created.days,
        [crate::model::DayName::Monday, crate::model::DayName::Friday]
    );
    assert!(
        parse_json_object::<CreateArgs>(arguments(&json!({
            "text": "x",
            "at": "2026-12-10T09:00",
            "atMs": 0
        })))
        .is_err()
    );
    let snooze: SnoozeArgs =
        parse_json_object(arguments(&json!({ "id": "rem-1" }))).expect("parsed");
    assert_eq!(snooze.minutes, None);
}

#[test]
fn the_tools_are_the_six_of_the_ticket() {
    let tools = tools::list();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "reminders.create",
            "reminders.list",
            "reminders.update",
            "reminders.done",
            "reminders.snooze",
            "reminders.cancel"
        ]
    );
}
