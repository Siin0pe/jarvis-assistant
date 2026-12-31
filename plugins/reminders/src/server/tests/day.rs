//! The day the user said is counted by the plugin, whatever the model wrote.

use jarvis_protocol::SaidTurn;

use super::{
    CancellationToken, Map, RemindersServer, Value, afternoon, arguments, json, response_text,
};
use crate::given;
use crate::names::RemindersTool;

/// The call of a model at 13:07 on Thursday 24 December 2026.
fn call(day: &str, time: &str, at: &str) -> Map<String, Value> {
    arguments(&json!({
        "daySaid": day,
        "timeSaid": time,
        "text": "sortir le chien",
        "at": at,
        "timeZone": "Europe/Paris"
    }))
}

async fn stored(server: &RemindersServer) -> Vec<String> {
    let state = server.reminders.state.lock().await;
    state.reminders.iter().map(|one| one.at.clone()).collect()
}

/// « Demain » was kept for the 1st of January, and « le 3 janvier » refused
/// as past.
#[tokio::test]
async fn a_wrong_date_of_the_model_does_not_move_the_day_said() {
    for (day, time, at, expected) in [
        (
            "demain",
            "à 11 h",
            "2027-01-01T11:00",
            "2026-12-25T11:00:00",
        ),
        (
            "après-demain",
            "à 9h",
            "2026-12-25T09:00",
            "2026-12-26T09:00:00",
        ),
        (
            "le 3 janvier",
            "à midi",
            "2026-01-03T12:00",
            "2027-01-03T12:00:00",
        ),
        (
            "",
            "le 2 février à 8 h",
            "2026-02-02T08:00",
            "2027-02-02T08:00:00",
        ),
        (
            "dans trois jours",
            "à 9 h",
            "2026-12-24T09:00",
            "2026-12-27T09:00:00",
        ),
        (
            "vendredi",
            "à 9 h",
            "2026-12-26T09:00",
            "2026-12-25T09:00:00",
        ),
        (
            "",
            "à quinze heures",
            "2026-12-24T15:00",
            "2026-12-24T15:00:00",
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let done = server.create(call(day, time, at), &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day} {time}: {text}");
        assert_eq!(stored(&server).await, [expected], "{day} {time}");

        // A change counts the day the same way.
        let id = server.reminders.state.lock().await.reminders[0].id.clone();
        let change = json!({
            "id": id, "daySaid": "demain", "timeSaid": "à 18 h", "at": "2027-01-01T18:00"
        });
        let done = server.update(arguments(&change), None, &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{text}");
        assert_eq!(stored(&server).await, ["2026-12-25T18:00:00"]);
    }
}

/// The stored date of the call `[daySaid, timeSaid, at]`, made for `request`,
/// none when it is refused.
async fn kept(request: &str, [day, time, at]: [&str; 3]) -> Vec<String> {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let mut call = call(day, time, at);
    let turn = SaidTurn {
        said: request.to_owned(),
        ..SaidTurn::default()
    };
    if given::check(RemindersTool::Create, &mut call, &[turn]).is_ok() {
        let done = server.create(call, &CancellationToken::new()).await;
        response_text(&done.expect("answered"));
    }
    stored(&server).await
}

/// The calls of the app that made no reminder: the model left out words the
/// user had said.
#[tokio::test]
async fn the_words_the_model_leaves_out_are_read_in_the_request() {
    let lunch = "rappelle-moi le 3 janvier à midi d'appeler Paul";
    let work = "rappelle moi le 5 janvier a 10h la réunion";
    let rent = "rappelle-moi le 2 février à 8 h de payer le loyer";
    let bins = "rappelle moi demain a 9h de sortir les poubelles stp";
    for (request, call, expected) in [
        (lunch, ["", "", "2026-01-03T12:00"], "2027-01-03T12:00:00"),
        (
            lunch,
            ["", "à midi", "2026-01-03T12:00"],
            "2027-01-03T12:00:00",
        ),
        (
            lunch,
            ["le 3 janvier", "", "2026-01-03T12:00"],
            "2027-01-03T12:00:00",
        ),
        (work, ["", "", "2026-01-05T10:00"], "2027-01-05T10:00:00"),
        (
            work,
            ["", "à 10h", "2026-01-05T10:00"],
            "2027-01-05T10:00:00",
        ),
        (
            rent,
            ["", "à 8 heures", "2026-02-02T08:00"],
            "2027-02-02T08:00:00",
        ),
        (bins, ["", "", "2027-01-01T09:00"], "2026-12-25T09:00:00"),
        (
            bins,
            ["", "à 9 heures", "2026-12-25T09:00"],
            "2026-12-25T09:00:00",
        ),
    ] {
        assert_eq!(kept(request, call).await, [expected], "{request} {call:?}");
    }
    // « La veille » is no day of today: a length beside it has no start.
    let before = "j'ai rendez-vous le 3 janvier, rappelle-moi la veille, 30 minutes avant";
    let call = ["le 3 janvier", "30 minutes", "2027-01-02T09:00"];
    assert_eq!(kept(before, call).await, [""; 0]);
    // Another hour than the model's, or no hour said: it is still asked for.
    for (request, call) in [
        (lunch, ["", "", "2026-01-03T09:00"]),
        (
            "rappelle-moi demain d'appeler Paul",
            ["demain", "", "2026-12-25T09:00"],
        ),
        (
            "j'ai rendez-vous demain à 9h, rappelle-moi",
            ["demain", "", "2026-12-25T09:00"],
        ),
    ] {
        assert_eq!(kept(request, call).await, [""; 0], "{request} {call:?}");
    }
}

/// « Rendez-vous le 3 janvier, rappelle-moi la veille »: the model copied the
/// 3rd beside the right date, and the reminder went to the 3rd.
#[tokio::test]
async fn the_day_of_an_appointment_does_not_move_the_day_before() {
    for (request, call) in [
        (
            "j'ai rendez-vous le 3 janvier, rappelle-moi la veille à 18h",
            ["le 3 janvier", "à 18h", "2027-01-02T18:00"],
        ),
        (
            "j'ai rendez-vous le 4 janvier, rappelle-moi deux jours avant à 18h",
            ["le 4 janvier", "à 18h", "2027-01-02T18:00"],
        ),
        (
            "j'ai une fête le 1er janvier, rappelle-moi le lendemain à 18h",
            ["", "demain à 18h", "2027-01-02T18:00"],
        ),
        (
            "j'ai une fête le 31, remind me two days later at 6 pm",
            ["dans deux jours", "à 18h", "2027-01-02T18:00"],
        ),
        (
            "j'ai un vol le 3 janvier, rappelle-moi le 2 à 18h",
            ["le 3 janvier", "à 18h", "2027-01-02T18:00"],
        ),
        (
            "My flight is on January 3, remind me the night before at 6 pm",
            ["January 3", "at 6 pm", "2027-01-02T18:00"],
        ),
    ] {
        assert_eq!(
            kept(request, call).await,
            ["2027-01-02T18:00:00"],
            "{request}"
        );
    }
}

/// The day after a party on the 3rd, and a reminder put off by two days: the
/// plugin does not know from which day to count, and the model's date holds.
#[tokio::test]
async fn a_day_counted_from_another_keeps_the_models_date() {
    for day in ["le lendemain", "le surlendemain", "deux jours", "a week"] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let done = server
            .create(call(day, "à 9 h", "2027-01-04T09:00"), &cancel)
            .await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day}: {text}");
        let id = server.reminders.state.lock().await.reminders[0].id.clone();
        let change = json!({ "id": id, "daySaid": day, "at": "2027-01-05T09:00" });
        let done = server.update(arguments(&change), None, &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day}: {text}");
        assert_eq!(stored(&server).await, ["2027-01-05T09:00:00"], "{day}");
    }
}

#[tokio::test]
async fn a_day_that_is_over_is_refused_even_with_a_date_to_come() {
    for (day, time, at) in [
        ("hier", "à 9 h", "2026-12-25T09:00"),
        ("avant-hier", "à 9 h", "2026-12-22T09:00"),
        ("le 24 décembre", "à 9 h", "2027-12-24T09:00"),
        ("le 3 janvier 2026", "à midi", "2026-01-03T12:00"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let done = server
            .create(call(day, time, at), &CancellationToken::new())
            .await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(is_error && text.contains("is over"), "{day}: {text}");
        assert_eq!(stored(&server).await, [""; 0]);
    }
}

/// « Le 3 janvier à midi », its day left out and written with this year: the
/// model is told to copy the day, which is then counted.
#[tokio::test]
async fn a_past_date_with_no_day_asks_the_model_for_the_words_of_the_day() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let cancel = CancellationToken::new();
    for time in ["à midi", "midi pour Paul"] {
        let done = server
            .create(call("", time, "2026-01-03T12:00"), &cancel)
            .await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(
            is_error && text.contains("is past, and daySaid is empty"),
            "{text}"
        );
        assert!(text.contains("then for 2026-12-25T12:00:00"), "{text}");
        assert_eq!(stored(&server).await, [""; 0]);
    }
    // The day is given, and is not read.
    let unread = call("la semaine prochaine", "à midi", "2026-01-03T12:00");
    let done = server.create(unread, &cancel).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(is_error && text.contains("is past, today is"), "{text}");
    let again = call("le 3 janvier", "à midi", "2026-01-03T12:00");
    let done = server.create(again, &cancel).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(!is_error, "{text}");
    assert_eq!(stored(&server).await, ["2027-01-03T12:00:00"]);
    // A change keeps the reminder's day, and not the next one.
    let id = server.reminders.state.lock().await.reminders[0].id.clone();
    let change = json!({
        "id": id, "daySaid": "", "timeSaid": "dix heures", "at": "2026-01-03T10:00"
    });
    let done = server.update(arguments(&change), None, &cancel).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(is_error && text.contains("is on 2027-01-03"), "{text}");
    // The window gives no words: there are none to copy.
    let window = json!({
        "text": "sortir", "at": "2026-01-03T12:00", "timeZone": "Europe/Paris"
    });
    let done = server.create(arguments(&window), &cancel).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(is_error && text.contains("is past, today is"), "{text}");
}

/// A timer starts now, whatever day the model wrote in `at`.
#[tokio::test]
async fn a_timer_still_starts_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let timer = arguments(&json!({
        "daySaid": "", "timeSaid": "dix minutes", "text": "Minuteur",
        "at": "2026-12-25T13:17", "timeZone": "Europe/Paris"
    }));
    let done = server.create(timer, &CancellationToken::new()).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(!is_error, "{text}");
    assert_eq!(stored(&server).await, ["2026-12-24T13:17:00"]);
}

/// The plugin counts the date from the codes, whatever language the words are
/// in (JAR-708). Said at 13:07 on Thursday 24 December 2026.
#[tokio::test]
async fn the_codes_of_the_model_give_the_date_in_any_language() {
    for (day_said, time_said, day, time, expected) in [
        (
            "mañana",
            "a las 9",
            "tomorrow",
            "09:00",
            "2026-12-25T09:00:00",
        ),
        (
            "el jueves",
            "a las 9",
            "thursday",
            "09:00",
            "2026-12-31T09:00:00",
        ),
        (
            "übermorgen",
            "um 9 Uhr",
            "+2",
            "09:00",
            "2026-12-26T09:00:00",
        ),
        (
            "in drei Tagen",
            "um 9 Uhr",
            "+3",
            "09:00",
            "2026-12-27T09:00:00",
        ),
        ("", "a las 15", "", "15:00", "2026-12-24T15:00:00"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let codes = json!({
            "daySaid": day_said, "day": day, "timeSaid": time_said, "time": time,
            "text": "x", "timeZone": "Europe/Paris"
        });
        let done = server.create(arguments(&codes), &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day_said}: {text}");
        assert_eq!(stored(&server).await, [expected], "{day_said}");
    }
}

#[tokio::test]
async fn a_change_counts_its_codes_and_keeps_what_they_leave_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let cancel = CancellationToken::new();
    let weekly = json!({
        "daySaid": "todos los lunes y jueves", "day": "", "timeSaid": "a las 19", "time": "19:00",
        "text": "las plantas", "repeat": "weekly", "days": ["monday", "thursday"],
        "timeZone": "Europe/Paris"
    });
    let done = server.create(arguments(&weekly), &cancel).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(!is_error && text.contains("2026-12-24 19:00"), "{text}");
    let id = server.reminders.state.lock().await.reminders[0].id.clone();
    for (day_said, time_said, day, time, expected) in [
        ("", "um 20 Uhr", "", "20:00", "2026-12-24T20:00:00"),
        ("morgen", "", "tomorrow", "", "2026-12-25T20:00:00"),
    ] {
        let change = json!({
            "id": id, "daySaid": day_said, "day": day, "timeSaid": time_said, "time": time
        });
        let done = server.update(arguments(&change), None, &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day} {time}: {text}");
        assert_eq!(stored(&server).await, [expected], "{day} {time}");
    }
}

/// Said at 13:07 on Thursday 24 December 2026.
#[tokio::test]
async fn a_repeat_starts_on_one_of_its_days() {
    for (day, repeat, days, expected) in [
        (
            "",
            "weekly",
            json!(["tuesday", "friday"]),
            "2026-12-25T19:00:00",
        ),
        (
            "monday",
            "weekly",
            json!(["monday", "thursday"]),
            "2026-12-24T19:00:00",
        ),
        ("+2", "weekdays", json!([]), "2026-12-28T19:00:00"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let codes = json!({
            "daySaid": "", "day": day, "timeSaid": "a las 19", "time": "19:00",
            "text": "x", "repeat": repeat, "days": days, "timeZone": "Europe/Paris"
        });
        let done = server.create(arguments(&codes), &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day} {repeat}: {text}");
        assert_eq!(stored(&server).await, [expected], "{day} {repeat}");
    }
}

#[tokio::test]
async fn codes_that_pass_over_the_words_or_the_past_are_refused() {
    for (day_said, time_said, day, time) in [
        ("demain", "à 15 h", "", "PT2H"),
        ("", "à 15 h", "2026-12-23", "15:00"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let codes = json!({
            "daySaid": day_said, "day": day, "timeSaid": time_said, "time": time,
            "text": "x", "timeZone": "Europe/Paris"
        });
        let done = server.create(arguments(&codes), &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(is_error, "{day} {time}: {text}");
        assert_eq!(stored(&server).await, [""; 0], "{day} {time}");
    }
}

#[tokio::test]
async fn a_changed_repeat_keeps_its_hour_and_skips_no_day() {
    for (repeat, days, snoozed, change) in [
        // A postponed ring is no new start.
        (
            "daily",
            json!([]),
            true,
            json!({ "day": "tomorrow", "time": "" }),
        ),
        // The first Friday, not the one after the next Monday.
        (
            "weekly",
            json!(["monday"]),
            false,
            json!({ "day": "friday", "time": "", "days": ["friday"] }),
        ),
        // New days with no code still start on one of them.
        (
            "weekly",
            json!(["monday"]),
            false,
            json!({ "day": "", "time": "", "days": ["friday"] }),
        ),
        // The days sent again as they were leave the named day alone.
        (
            "weekly",
            json!(["monday"]),
            false,
            json!({ "day": "friday", "time": "19:00", "days": ["monday"] }),
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let first = json!({
            "daySaid": "", "day": "", "timeSaid": "a las 19", "time": "19:00",
            "text": "x", "repeat": repeat, "days": days, "timeZone": "Europe/Paris"
        });
        let done = server.create(arguments(&first), &cancel).await;
        done.expect("answered");
        let id = server.reminders.state.lock().await.reminders[0].id.clone();
        if snoozed {
            let by = json!({ "id": id, "minutes": 10 });
            let done = server.snooze(arguments(&by), &cancel).await;
            done.expect("answered");
        }
        let mut change = change;
        change["id"] = json!(id);
        change["daySaid"] = json!("");
        change["timeSaid"] = json!("");
        let done = server.update(arguments(&change), None, &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{text}");
        assert_eq!(stored(&server).await, ["2026-12-25T19:00:00"], "{change}");
    }
}
