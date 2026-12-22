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
        "at": "2099-12-10T09:00",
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
            "at": "2099-12-10T09:00",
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

fn response_text(response: &CallToolResponse) -> (bool, String) {
    let CallToolResponse::Complete(result) = response else {
        panic!("expected a completed tool result, got {response:?}");
    };
    let text = result
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    (result.is_error.unwrap_or(false), text)
}

#[tokio::test]
async fn create_refuses_missing_day_or_time_and_creates_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = RemindersServer::open(dir.path()).expect("server opens");
    let cancel = CancellationToken::new();

    for (payload, expected) in [
        (
            json!({
                "daySaid": "demain",
                "timeSaid": "",
                "text": "appeler le garage",
                "at": "2099-12-13T09:00",
                "timeZone": "Europe/Paris"
            }),
            "Not created: the user gave no time. Ask the user for it, and propose none.",
        ),
        (
            json!({
                "daySaid": "",
                "timeSaid": "dans trois jours",
                "text": "appeler le garage",
                "at": "2099-12-15T19:30",
                "timeZone": "Europe/Paris"
            }),
            "Not created: the user gave no time. Ask the user for it, and propose none.",
        ),
        (
            json!({
                "daySaid": "",
                "timeSaid": "in three days",
                "text": "pay the invoice",
                "at": "2099-12-15T19:30",
                "timeZone": "Europe/Paris"
            }),
            "Not created: the user gave no time. Ask the user for it, and propose none.",
        ),
        (
            json!({
                "daySaid": "",
                "timeSaid": "à 9 heures",
                "text": "payer le loyer",
                "at": "2099-12-13T09:00",
                "timeZone": "Europe/Paris",
                "repeat": "monthly"
            }),
            "Not created: the user gave no day. Ask the user for it, and propose none.",
        ),
        (
            json!({
                "daySaid": "",
                "timeSaid": "",
                "text": "relever le compteur",
                "at": "2099-12-13T09:00",
                "timeZone": "Europe/Paris",
                "repeat": "yearly"
            }),
            "Not created: the user gave no day and no time. Ask the user for it, and propose none.",
        ),
        (
            json!({
                "daySaid": "",
                "timeSaid": "vendredi à 9 heures",
                "text": "appeler le garage",
                "at": "2099-12-26T09:00",
                "timeZone": "Europe/Paris"
            }),
            "nothing was changed: you wrote a wrong date in \"at\": 2099-12-26 is a Saturday, the \
             user said Friday. The user made no mistake: work out \"at\" again from today and call \
             the tool again now, without asking.",
        ),
    ] {
        let response = server
            .create(arguments(&payload), &cancel)
            .await
            .expect("returns a tool error result, not an RPC error");
        let (is_error, text) = response_text(&response);
        assert!(is_error, "expected an error result for {payload}");
        assert_eq!(text, expected, "for {payload}");
    }

    let listed = server
        .list(arguments(&json!({})), &cancel)
        .await
        .expect("list");
    let (is_error, text) = response_text(&listed);
    assert!(!is_error);
    assert_eq!(text, "No reminder.");
    assert!(
        !dir.path().join("reminders.json").exists(),
        "no file is written when every call was refused"
    );
}

#[tokio::test]
async fn create_accepts_a_call_without_said_fields_and_one_with_valid_said_fields() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = RemindersServer::open(dir.path()).expect("server opens");
    let cancel = CancellationToken::new();

    // Window call: `{ text, at }` alone, no `daySaid` or `timeSaid`.
    let from_window = server
        .create(
            arguments(&json!({
                "text": "appeler Paul",
                "at": "2099-12-13T09:00",
                "timeZone": "Europe/Paris"
            })),
            &cancel,
        )
        .await
        .expect("window call succeeds");
    let (is_error, text) = response_text(&from_window);
    assert!(!is_error, "{text}");
    assert!(text.contains("appeler Paul"), "{text}");

    // Model call with valid `daySaid` and `timeSaid`.
    let from_model = server
        .create(
            arguments(&json!({
                "daySaid": "demain",
                "timeSaid": "à neuf heures",
                "text": "appeler le garage",
                "at": "2099-12-13T09:00",
                "timeZone": "Europe/Paris"
            })),
            &cancel,
        )
        .await
        .expect("model call succeeds");
    let (is_error, text) = response_text(&from_model);
    assert!(!is_error, "{text}");
    assert!(text.contains("appeler le garage"), "{text}");
}
