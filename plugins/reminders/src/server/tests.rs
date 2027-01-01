//! The MCP face: the notice a reminder rings, the arguments it takes, and the
//! notification it sends.

use serde_json::{Value, json};

use super::{
    Arc, CallToolResponse, CancellationToken, ContentBlock, CreateArgs, MCP_META_NAMES,
    MCP_META_RECORDED, Map, NOTICES_KEPT, Reminders, RemindersServer, SnoozeArgs, mpsc,
    parse_json_object, ring, tools,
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
        (["tomorrow", "", "once"], "no time was given"),
        (["", "09:00", "monthly"], "no day was given"),
        (["", "", "yearly"], "no day and no time were given"),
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
    assert!(!told.contains("Another reminder"), "{told}");
    let (_, told) = made(&server, ["", "PT10M", "minuteur"]).await;
    assert!(told.contains("Another reminder"), "{told}");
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
    let CallToolResponse::Complete(result) = &listed else {
        panic!("a result at once");
    };
    let meta = result.meta.as_ref().expect("the names");
    let names = meta.0[MCP_META_NAMES].as_object().expect("the names");
    assert_eq!(names.len(), 2);
    assert!(names.values().any(|name| name == "le garage"), "{names:?}");
    assert!(names.values().any(|name| name == "Minuteur"), "{names:?}");
    let (_, listed) = response_text(&listed);
    let first = listed.lines().next().unwrap_or_default();
    assert!(first.contains("13:17"), "{listed}");
}

/// A listing with days says them and counts what rings on the others, so days
/// understood wrong never hide a reminder.
#[tokio::test]
async fn a_list_of_some_days_says_them_and_counts_the_others() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    made(&server, ["tomorrow", "18:00", "le garage"]).await;
    let call = arguments(&json!({ "from": "today" }));
    let listed = server.list(call, &CancellationToken::new()).await;
    let (_, told) = response_text(&listed.expect("listed"));
    assert_eq!(
        told,
        "No reminder.\nDays looked at: 2026-12-24 to 2026-12-24. On other days: 1."
    );
}

/// The core adds this date to the receipt (ADR-0236).
#[tokio::test]
async fn a_new_reminder_gives_its_date_for_the_receipt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let call = arguments(&json!({
        "day": "tomorrow", "time": "18:00", "text": "le garage", "timeZone": "Europe/Paris"
    }));
    let created = server.create(call, &CancellationToken::new()).await;
    let Ok(CallToolResponse::Complete(result)) = created else {
        panic!("a result at once");
    };
    let meta = result.meta.expect("a meta");
    assert_eq!(
        meta.0[MCP_META_RECORDED]["fr"],
        "vendredi 25 décembre à 18:00"
    );
}

/// Creating, changing or postponing a reminder names it in `_meta["jarvis/names"]`
/// so later turns can act on it and show its current name on the card (ADR-0239).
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
    let meta = result.meta.as_ref().expect("meta");
    assert!(meta.0.contains_key(MCP_META_RECORDED), "an update's date");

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
    let meta = result.meta.as_ref().expect("meta");
    assert!(meta.0.contains_key(MCP_META_RECORDED), "a snooze's date");
}
