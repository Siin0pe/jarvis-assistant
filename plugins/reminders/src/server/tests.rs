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
mod length;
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

/// Thursday 24 December 2026, 13:07 in Paris.
struct Afternoon;

impl ring::Clock for Afternoon {
    fn now_ms(&self) -> u64 {
        1_798_114_020_000
    }
}

/// « Rappelle-moi à quinze heures », said at 13:07, was kept for the next
/// day (JAR-526).
#[tokio::test]
async fn an_hour_with_no_day_is_kept_for_the_next_time_it_comes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let cancel = CancellationToken::new();
    let call = |day: &str, time: &str, at: &str| {
        arguments(&json!({
            "daySaid": day,
            "timeSaid": time,
            "text": "sortir le chien",
            "at": at,
            "timeZone": "Europe/Paris"
        }))
    };
    let hour = "à quinze heures";

    let refused = server
        .create(call("", hour, "2026-12-25T15:00"), &cancel)
        .await
        .expect("a tool error");
    let (is_error, text) = response_text(&refused);
    assert!(is_error, "{text}");
    assert!(text.contains("\"at\" is 2026-12-24T15:00:00"), "{text}");

    for (day, time, at) in [
        ("", hour, "2026-12-24T15:00"),
        ("demain", hour, "2026-12-25T15:00"),
        ("", "vendredi à 15 h", "2026-12-25T15:00"),
        ("", "dans 30 heures", "2026-12-25T19:07"),
        ("", "30 heures", "2026-12-25T19:07"),
        ("", "une heure avant", "2027-01-08T13:00"),
    ] {
        let kept = server.create(call(day, time, at), &cancel).await;
        let (is_error, text) = response_text(&kept.expect("created"));
        assert!(!is_error, "{day} {time}: {text}");
    }
}

/// A server at 13:07 on 24 December 2026.
fn afternoon(dir: &tempfile::TempDir) -> RemindersServer {
    let mut server = RemindersServer::open(dir.path()).expect("server opens");
    server.reminders =
        Arc::new(Reminders::open(dir.path().into(), Arc::new(Afternoon)).expect("opened"));
    server
}

/// Whether a call with these words is refused, and what the model reads.
async fn said(server: &RemindersServer, [day, time, text, at]: [&str; 4]) -> (bool, String) {
    let call = arguments(&json!({
        "daySaid": day,
        "timeSaid": time,
        "text": text,
        "at": at,
        "timeZone": "Europe/Paris"
    }));
    let response = server.create(call, &CancellationToken::new()).await;
    response_text(&response.expect("a tool result"))
}

/// A date the model may write wrong.
const TOMORROW: &str = "2026-12-25T18:00";

/// The timers tried in the application: the model's date was up to a minute
/// short, and « dix heures » was kept beside a date ten minutes away
/// (JAR-526).
#[tokio::test]
async fn a_timer_starts_now_whatever_date_the_model_wrote() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for (day, time, text, at, rings) in [
        ("", "dix minutes", "Minuteur", TOMORROW, "24 13:17"),
        (
            "maintenant",
            "2 heures",
            "Minuteur thé",
            TOMORROW,
            "24 15:07",
        ),
        (
            "là, maintenant",
            "sur 3 minutes",
            "Compte à rebours",
            TOMORROW,
            "24 13:10",
        ),
        ("", "dans une heure et demie", "le four", "", "24 14:37"),
        (
            "",
            "de deux heures",
            "Minuteur four",
            "2026-12-25T02:00",
            "24 15:07",
        ),
        (
            "",
            "3 heures",
            "Minuteur pain",
            "2026-12-24T15:00",
            "24 16:07",
        ),
        (
            "",
            "3 heures",
            "Minuteur four",
            "2026-12-25T03:00",
            "24 16:07",
        ),
        (
            "dans 4 minutes",
            "4 minutes",
            "Minuteur",
            TOMORROW,
            "24 13:11",
        ),
        ("right away", "neuf minutes", "Timer", TOMORROW, "24 13:16"),
    ] {
        let (refused, told) = said(&server, [day, time, text, at]).await;
        assert!(!refused, "{time}: {told}");
        assert!(
            told.contains(&format!("rings today, 2026-12-{rings}")),
            "{time}: {told}"
        );
        assert!(told.contains("list nothing"), "{told}");
        assert!(!told.contains("there are two"), "{told}");
    }
    let (_, told) = said(&server, ["", "10 minutes", "minuteur", TOMORROW]).await;
    assert!(told.contains("there are two"), "{told}");
}

/// The model wrote these confirmations, and could copy a time wrong.
#[tokio::test]
async fn a_new_timer_is_told_with_the_one_that_runs() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    said(&server, ["", "10 minutes", "Minuteur", ""]).await;
    said(&server, ["demain", "à 18 h", "le garage", TOMORROW]).await;
    said(&server, ["", "20 minutes", "Minuteur", ""]).await;
    let state = server.reminders.state.lock().await;
    let last = state.reminders.last().expect("a timer").id.clone();
    let now = server.reminders.clock.now_ms();
    let told = created_answer(&state, &last, true, now).expect("an answer");
    assert_eq!(
        told.get(Lang::Fr),
        "C'est noté : Minuteur, 13:27.\nIl y a aussi : Minuteur, 13:17."
    );
}

/// The user says when it starts, or an hour: the date is the model's.
#[tokio::test]
async fn a_start_or_an_hour_the_user_gave_is_kept() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for (day, time, text, at) in [
        (
            "demain",
            "dix minutes à 18 h",
            "Minuteur",
            "2026-12-25T18:10",
        ),
        (
            "",
            "à 18 h, un minuteur de dix minutes",
            "Minuteur",
            "2026-12-24T18:10",
        ),
        (
            "",
            "dix minutes dans une heure",
            "Minuteur",
            "2026-12-24T14:17",
        ),
        ("", "until 6:30 pm", "Timer", "2026-12-24T18:30"),
        ("", "pour 18 h 30", "Minuteur soir", "2026-12-24T18:30"),
        ("", "18 h 45", "Minuteur", "2026-12-24T18:45"),
        ("demain", "neuf", "le livre", "2026-12-25T09:00"),
    ] {
        let (refused, told) = said(&server, [day, time, text, at]).await;
        assert!(!refused, "{time}: {told}");
        assert!(told.contains(&at.replace('T', " ")), "{time}: {told}");
        assert!(!told.contains("list nothing"), "{told}");
    }
}

#[tokio::test]
async fn a_delay_with_no_unit_or_that_cannot_be_read_creates_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for (day, time, text, expected) in [
        ("", "dix", "Minuteur", "minutes or hours"),
        ("demain", "dix", "Minuteur", "minutes or hours"),
        ("", "dans dix", "le four", "minutes or hours"),
        // The answer to « À quelle heure ? »: written again, not asked again.
        ("", "dix-huit", "le four", "\"à\" before it"),
    ] {
        let (refused, told) = said(&server, [day, time, text, TOMORROW]).await;
        assert!(refused && told.contains(expected), "{time}: {told}");
    }
    assert!(!dir.path().join("reminders.json").exists());
}

/// Jarvis announced the first line of the list, another reminder's.
#[tokio::test]
async fn the_next_to_ring_is_listed_first() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    said(&server, ["demain", "à 18 h", "le garage", TOMORROW]).await;
    said(&server, ["", "dix minutes", "Minuteur", ""]).await;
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

/// The model counted « vendredi » wrong twice in a row: the refusal counts it.
#[tokio::test]
async fn a_wrong_weekday_is_refused_with_the_right_date() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let wrong = [
        "",
        "vendredi à 9 heures",
        "appeler le garage",
        "2099-12-26T09:00",
    ];
    let (refused, told) = said(&server, wrong).await;
    assert!(refused, "{told}");
    let next = told.split("The next Friday is ").nth(1).expect("the date");
    let next = next.trim_end_matches('.');
    let right = ["", wrong[1], wrong[2], &format!("{next}T09:00")];
    let (refused, told) = said(&server, right).await;
    assert!(!refused, "{told}");
}

#[tokio::test]
async fn a_weekday_said_alone_is_counted_by_the_plugin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    // A Thursday at 13:07: this one's 9 o'clock has passed.
    for (day, time, at, rings) in [
        (
            "vendredi",
            "à 9 heures",
            "2026-12-28T09:00",
            "2026-12-25 09:00",
        ),
        (
            "jeudi",
            "à 9 heures",
            "2026-12-26T09:00",
            "2026-12-31 09:00",
        ),
        (
            "ce jeudi",
            "à 20 heures",
            "2026-12-26T20:00",
            "2026-12-24 20:00",
        ),
        // Last Saturday, and this Thursday's 9 o'clock.
        (
            "samedi",
            "à 10 heures",
            "2026-12-19T10:00",
            "2026-12-26 10:00",
        ),
        (
            "jeudi",
            "à 9 heures",
            "2026-12-24T09:00",
            "2026-12-31 09:00",
        ),
    ] {
        let (refused, told) = said(&server, [day, time, "le garage", at]).await;
        assert!(!refused && told.contains(rings), "{day}: {told}");
    }
}

/// « Tous les lundis et jeudis » made one reminder, for Monday alone.
#[tokio::test]
async fn days_that_come_back_need_a_repeat() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for day in ["tous les lundis et jeudis", "chaque jour", "every Monday"] {
        let (refused, told) = said(&server, [day, "à 19 h", "les plantes", TOMORROW]).await;
        assert!(refused && told.contains("\"repeat\" is missing"), "{told}");
    }
    let (refused, told) = said(&server, ["demain", "à 19 h", "les plantes", TOMORROW]).await;
    assert!(!refused, "{told}");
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
                "daySaid": "demain",
                "timeSaid": "à 18 h",
                "text": "Appeler le garage",
                "at": TOMORROW,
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
