//! The MCP face: the notice a reminder rings, the arguments it takes, and the
//! notification it sends.

use jarvis_protocol::Lang;
use serde_json::{Value, json};

use super::{
    Arc, COUNTED_FROM_ITS_END, COUNTED_FROM_NOW, CallToolResponse, CancellationToken, ContentBlock,
    CreateArgs, MCP_META_ANSWER, MCP_META_NAMES, Map, NOTICES_KEPT, Reminders, RemindersServer,
    SnoozeArgs, created_answer, mpsc, parse_json_object, ring, tools,
};

mod day;
mod update;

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
async fn create_refuses_an_empty_time_or_day_and_creates_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for ([day, time, repeat], expected) in [
        (["tomorrow", "", "once"], "the user gave no time"),
        (["", "09:00", "monthly"], "the user gave no day."),
        (["", "", "yearly"], "the user gave no day and no time"),
    ] {
        let call = json!({ "day": day, "time": time, "repeat": repeat, "text": "x" });
        let done = server
            .create(arguments(&call), &CancellationToken::new())
            .await;
        let (is_error, text) = response_text(&done.expect("a tool result"));
        assert!(is_error && text.contains(expected), "{call}: {text}");
    }
    assert!(
        !dir.path().join("reminders.json").exists(),
        "no file is written when every call was refused"
    );
}

/// The reminders window writes `at` and no code.
#[tokio::test]
async fn create_takes_the_windows_date() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let call = json!({
        "text": "appeler Paul", "at": "2099-12-13T09:00", "timeZone": "Europe/Paris"
    });
    let done = server
        .create(arguments(&call), &CancellationToken::new())
        .await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(!is_error && text.contains("appeler Paul"), "{text}");
}

/// Thursday 24 December 2026, 13:07 in Paris.
struct Afternoon;

impl ring::Clock for Afternoon {
    fn now_ms(&self) -> u64 {
        1_798_114_020_000
    }
}

/// A server at 13:07 on 24 December 2026.
fn afternoon(dir: &tempfile::TempDir) -> RemindersServer {
    let mut server = RemindersServer::open(dir.path()).expect("server opens");
    server.reminders =
        Arc::new(Reminders::open(dir.path().into(), Arc::new(Afternoon)).expect("opened"));
    server
}

/// Whether a call with these codes is refused, and what the model reads.
async fn made(server: &RemindersServer, [day, time, text]: [&str; 3]) -> (bool, String) {
    let call = arguments(&json!({
        "day": day, "time": time, "text": text, "timeZone": "Europe/Paris"
    }));
    let response = server.create(call, &CancellationToken::new()).await;
    response_text(&response.expect("a tool result"))
}

#[tokio::test]
async fn a_duration_rings_that_long_after_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let (refused, told) = made(&server, ["", "PT10M", "Minuteur"]).await;
    assert!(!refused, "{told}");
    assert!(told.contains("rings today, 2026-12-24 13:17"), "{told}");
    assert!(told.ends_with(COUNTED_FROM_NOW), "{told}");
    assert!(!told.contains("there are two"), "{told}");
    let (_, told) = made(&server, ["", "PT10M", "minuteur"]).await;
    assert!(told.contains("there are two"), "{told}");
}

/// The model wrote these confirmations, and could copy a time wrong.
#[tokio::test]
async fn a_new_reminder_is_told_with_its_twin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    made(&server, ["", "PT10M", "Minuteur"]).await;
    made(&server, ["", "PT10M", "Minuteur"]).await;
    let state = server.reminders.state.lock().await;
    let last = state.reminders.last().expect("a timer").id.clone();
    let now = server.reminders.clock.now_ms();
    let told = created_answer(&state, &last, now).expect("an answer");
    assert_eq!(
        told.get(Lang::Fr),
        "C'est noté : Minuteur, 13:17.\nIl y a aussi : Minuteur, 13:17."
    );
}

/// Jarvis announced the first line of the list, another reminder's.
#[tokio::test]
async fn the_next_to_ring_is_listed_first() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    made(&server, ["tomorrow", "18:00", "le garage"]).await;
    made(&server, ["", "PT10M", "Minuteur"]).await;
    let listed = server
        .list(arguments(&json!({})), &CancellationToken::new())
        .await;
    let listed = listed.expect("listed");
    // What Jarvis says keeps the order (ADR-0166).
    let CallToolResponse::Complete(result) = &listed else {
        panic!("a result at once");
    };
    let meta = result.meta.as_ref().expect("an answer");
    let said = meta.0[MCP_META_ANSWER]["fr"].as_str();
    assert_eq!(
        said.and_then(|said| said.lines().next()),
        Some("Minuteur, 13:17.")
    );
    let names = meta.0[MCP_META_NAMES].as_object().expect("the names");
    assert_eq!(names.len(), 2);
    assert!(names.values().any(|name| name == "le garage"), "{names:?}");
    assert!(names.values().any(|name| name == "Minuteur"), "{names:?}");
    let (_, listed) = response_text(&listed);
    let first = listed.lines().next().unwrap_or_default();
    assert!(first.contains("13:17"), "{listed}");
}

/// Creating, changing or postponing a reminder names it in `_meta["jarvis/names"]`
/// so later turns can act on it and show its current name on the card (ADR-0184).
#[tokio::test]
async fn create_update_and_snooze_name_the_reminder_in_meta() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let cancel = CancellationToken::new();

    let created = server
        .create(
            arguments(&json!({
                "day": "tomorrow",
                "time": "18:00",
                "text": "Appeler le garage",
                "timeZone": "Europe/Paris"
            })),
            &cancel,
        )
        .await
        .expect("created");
    let CallToolResponse::Complete(result) = &created else {
        panic!("a completed result");
    };
    let names = result.meta.as_ref().expect("meta").0[MCP_META_NAMES]
        .as_object()
        .expect("names object");
    assert_eq!(names.len(), 1);
    let (id, name) = names.iter().next().expect("one reminder");
    assert_eq!(name, "Appeler le garage");
    let id = id.clone();

    let updated = server
        .update(
            arguments(&json!({
                "id": id,
                "text": "Appeler le garage Renault"
            })),
            None,
            &cancel,
        )
        .await
        .expect("updated");
    let CallToolResponse::Complete(result) = &updated else {
        panic!("a completed result");
    };
    let names = result.meta.as_ref().expect("meta").0[MCP_META_NAMES]
        .as_object()
        .expect("names object");
    assert_eq!(names.get(&id), Some(&json!("Appeler le garage Renault")));

    // Only a reminder that has already rung can be snoozed from now.
    {
        let mut state = server.reminders.state.lock().await;
        let rung = crate::store::next_ms(&state.reminders[0]).expect("a time");
        state.reminders[0].last_rung_ms = rung;
    }

    let snoozed = server
        .snooze(arguments(&json!({ "id": id, "minutes": 10 })), &cancel)
        .await
        .expect("snoozed");
    let CallToolResponse::Complete(result) = &snoozed else {
        panic!("a completed result");
    };
    let names = result.meta.as_ref().expect("meta").0[MCP_META_NAMES]
        .as_object()
        .expect("names object");
    assert_eq!(names.get(&id), Some(&json!("Appeler le garage Renault")));
}
