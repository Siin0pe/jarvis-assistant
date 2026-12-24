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
    let mut server = RemindersServer::open(dir.path()).expect("server opens");
    server.reminders =
        Arc::new(Reminders::open(dir.path().into(), Arc::new(Afternoon)).expect("opened"));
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

/// The timers tried in the application: the model's date was up to a minute
/// short, « dix heures » was kept beside a date ten minutes away, and Jarvis
/// said the date of another reminder (JAR-526).
#[tokio::test]
async fn a_timer_starts_now_whatever_date_the_model_wrote() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut server = RemindersServer::open(dir.path()).expect("server opens");
    server.reminders =
        Arc::new(Reminders::open(dir.path().into(), Arc::new(Afternoon)).expect("opened"));
    let cancel = CancellationToken::new();
    let call = |day: &str, time: &str, text: &str, at: &str| {
        arguments(&json!({
            "daySaid": day,
            "timeSaid": time,
            "text": text,
            "at": at,
            "timeZone": "Europe/Paris"
        }))
    };
    let tomorrow = "2026-12-25T18:00";
    for (day, time, text, at, rings) in [
        ("", "dix minutes", "Minuteur", tomorrow, "2026-12-24 13:17"),
        (
            "maintenant",
            "2 heures",
            "Minuteur thé",
            tomorrow,
            "2026-12-24 15:07",
        ),
        (
            "",
            "dans une heure et demie",
            "le four",
            "",
            "2026-12-24 14:37",
        ),
        (
            "",
            "de deux heures",
            "Minuteur four",
            "2026-12-25T02:00",
            "2026-12-24 15:07",
        ),
        (
            "",
            "3 heures",
            "Minuteur four",
            "2026-12-25T03:00",
            "2026-12-24 16:07",
        ),
        // The user says when it starts, or an hour: the date is the model's.
        (
            "",
            "à 18 h, un minuteur de dix minutes",
            "Minuteur",
            "2026-12-24T18:10",
            "2026-12-24 18:10",
        ),
        (
            "",
            "pour 18 h 30",
            "Minuteur",
            "2026-12-24T18:30",
            "2026-12-24 18:30",
        ),
        (
            "demain",
            "dix minutes à 18 h",
            "Minuteur",
            "2026-12-25T18:10",
            "2026-12-25 18:10",
        ),
    ] {
        let made = server.create(call(day, time, text, at), &cancel).await;
        let (is_error, said) = response_text(&made.expect("created"));
        assert!(!is_error, "{time}: {said}");
        assert!(said.contains(&format!("next {rings}")), "{time}: {said}");
        assert_eq!(
            said.contains("list nothing"),
            at != rings.replace(' ', "T"),
            "{said}"
        );
        assert!(!said.contains("there are two"), "{said}");
    }

    let twin = server.create(call("", "10 minutes", "minuteur", tomorrow), &cancel);
    let (_, said) = response_text(&twin.await.expect("created"));
    assert!(said.contains("there are two"), "{said}");

    for (day, time, text, told) in [
        ("", "dix", "Minuteur", "minutes or hours"),
        ("demain", "dix", "Minuteur", "minutes or hours"),
        ("", "dans 1,5 heure", "Minuteur", "1 h 30"),
    ] {
        let refused = server.create(call(day, time, text, tomorrow), &cancel);
        let (is_error, said) = response_text(&refused.await.expect("a tool error"));
        assert!(is_error && said.contains(told), "{time}: {said}");
    }

    // The next to ring comes first, whatever the order they were made in.
    let listed = server.list(arguments(&json!({})), &cancel).await;
    let (_, listed) = response_text(&listed.expect("listed"));
    let first = listed.lines().next().unwrap_or_default();
    assert!(first.contains("13:17"), "{listed}");
    let last = listed.lines().last().unwrap_or_default();
    assert!(last.contains("tomorrow"), "{listed}");
}
