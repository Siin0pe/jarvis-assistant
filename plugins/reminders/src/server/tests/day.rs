//! The date is counted by the plugin from the codes of the model.

use super::{CancellationToken, RemindersServer, afternoon, arguments, json, response_text};

async fn stored(server: &RemindersServer) -> Vec<String> {
    let state = server.reminders.state.lock().await;
    state.reminders.iter().map(|one| one.at.clone()).collect()
}

/// The plugin counts the date from the codes (JAR-708). Said at 13:07 on
/// Thursday 24 December 2026.
#[tokio::test]
async fn the_codes_of_the_model_give_the_date() {
    for (day, time, expected) in [
        ("tomorrow", "09:00", "2026-12-25T09:00:00"),
        ("thursday", "09:00", "2026-12-31T09:00:00"),
        ("+2", "09:00", "2026-12-26T09:00:00"),
        ("+3", "09:00", "2026-12-27T09:00:00"),
        ("", "15:00", "2026-12-24T15:00:00"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let server = afternoon(&dir);
        let cancel = CancellationToken::new();
        let codes = json!({
            "day": day, "time": time, "text": "x", "timeZone": "Europe/Paris"
        });
        let done = server.create(arguments(&codes), &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day} {time}: {text}");
        assert_eq!(stored(&server).await, [expected], "{day} {time}");
    }
}

#[tokio::test]
async fn a_change_counts_its_codes_and_keeps_what_they_leave_empty() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let cancel = CancellationToken::new();
    let weekly = json!({
        "day": "", "time": "19:00",
        "text": "las plantas", "repeat": "weekly", "days": ["monday", "thursday"],
        "timeZone": "Europe/Paris"
    });
    let done = server.create(arguments(&weekly), &cancel).await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(!is_error && text.contains("2026-12-24 19:00"), "{text}");
    let id = server.reminders.state.lock().await.reminders[0].id.clone();
    for (day, time, expected) in [
        ("", "20:00", "2026-12-24T20:00:00"),
        ("tomorrow", "", "2026-12-25T20:00:00"),
    ] {
        let change = json!({ "id": id, "day": day, "time": time });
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
            "day": day, "time": "19:00",
            "text": "x", "repeat": repeat, "days": days, "timeZone": "Europe/Paris"
        });
        let done = server.create(arguments(&codes), &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{day} {repeat}: {text}");
        assert_eq!(stored(&server).await, [expected], "{day} {repeat}");
    }
}

#[tokio::test]
async fn codes_in_the_past_are_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let codes = json!({
        "day": "2026-12-23", "time": "15:00", "text": "x", "timeZone": "Europe/Paris"
    });
    let done = server
        .create(arguments(&codes), &CancellationToken::new())
        .await;
    let (is_error, text) = response_text(&done.expect("answered"));
    assert!(is_error && text.contains("is past"), "{text}");
    assert_eq!(stored(&server).await, [""; 0]);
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
            "day": "", "time": "19:00",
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
        let done = server.update(arguments(&change), None, &cancel).await;
        let (is_error, text) = response_text(&done.expect("answered"));
        assert!(!is_error, "{text}");
        assert_eq!(stored(&server).await, ["2026-12-25T19:00:00"], "{change}");
    }
}
