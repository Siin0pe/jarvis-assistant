//! `reminders.update`: a timer whose duration changes is counted again from
//! now, and a change refused or unreadable leaves it running (JAR-636).

use jarvis_protocol::PluginNoticeMessage;

use super::{
    COUNTED_FROM_ITS_END, COUNTED_FROM_NOW, CancellationToken, Map, NOTICES_KEPT, RemindersServer,
    Value, afternoon, arguments, json, made, mpsc, response_text, ring,
};

/// The server at 13:07 with one reminder, made from its codes, and the
/// reminder's id.
async fn with_reminder(dir: &tempfile::TempDir, codes: [&str; 3]) -> (RemindersServer, String) {
    let server = afternoon(dir);
    let (refused, told) = made(&server, codes).await;
    assert!(!refused, "{told}");
    let id = {
        let state = server.reminders.state.lock().await;
        state.reminders[0].id.clone()
    };
    (server, id)
}

/// A timer of ten minutes, due at 13:17.
async fn with_timer(dir: &tempfile::TempDir) -> (RemindersServer, String) {
    with_reminder(dir, ["", "PT10M", "Minuteur"]).await
}

/// A reminder for the next day at 18:00.
async fn with_garage(dir: &tempfile::TempDir) -> (RemindersServer, String) {
    with_reminder(dir, ["tomorrow", "18:00", "le garage"]).await
}

/// What `reminders.update` answers to `fields` about `id`.
async fn update(server: &RemindersServer, id: &str, mut fields: Value) -> (bool, String) {
    fields["id"] = json!(id);
    let response = server
        .update(arguments(&fields), None, &CancellationToken::new())
        .await;
    response_text(&response.expect("a tool result"))
}

/// Checks that `fields` are refused and that the reminders stay as they were.
async fn refused(server: &RemindersServer, id: &str, fields: Value) -> String {
    let before = server.reminders.state.lock().await.clone();
    let (is_error, told) = update(server, id, fields).await;
    assert!(is_error, "{told}");
    assert_eq!(*server.reminders.state.lock().await, before, "{told}");
    told
}

#[tokio::test]
async fn a_new_duration_is_counted_from_now_and_leaves_one_timer() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let (is_error, told) = update(&server, &id, json!({ "time": "PT5M" })).await;
    assert!(!is_error, "{told}");
    assert!(
        told.contains("now « Minuteur » (once), rings today, 2026-12-24 13:12"),
        "{told}"
    );
    assert!(told.ends_with(COUNTED_FROM_NOW), "{told}");
    let listed = server.list(Map::new(), &CancellationToken::new()).await;
    let (_, listed) = response_text(&listed.expect("listed"));
    assert_eq!(listed.lines().count(), 1, "{listed}");
    assert!(listed.contains("13:12"), "{listed}");
}

#[tokio::test]
async fn a_new_duration_closes_the_notice_the_timer_rang() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let (sender, mut receiver) = mpsc::channel(NOTICES_KEPT);
    *server.reminders.notices.lock() = Some(sender);
    let (is_error, told) = update(&server, &id, json!({ "time": "PT5M" })).await;
    assert!(!is_error, "{told}");
    let closed = std::iter::from_fn(|| receiver.try_recv().ok()).any(|message| {
        matches!(message, PluginNoticeMessage::Clear(clear) if clear.tag == ring::tag(&id))
    });
    assert!(closed);
}

/// « Rajoute cinq minutes » gave 4.0 to 4.7: the model read the end to the
/// minute. The plugin counts from the end the timer had.
#[tokio::test]
async fn time_added_or_taken_off_is_counted_from_the_end_the_timer_had() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let end = async || {
        let state = server.reminders.state.lock().await;
        crate::store::next_ms(&state.reminders[0])
            .expect("a time")
            .expect("to come")
    };
    for (time, moved) in [
        ("+PT5M", 300_000),
        ("-PT2M", -120_000),
        ("+PT1H", 3_600_000),
        ("-PT90S", -90_000),
    ] {
        let before = end().await;
        let (is_error, told) = update(&server, &id, json!({ "time": time })).await;
        assert!(!is_error, "{time}: {told}");
        assert!(told.ends_with(COUNTED_FROM_ITS_END), "{told}");
        assert_eq!(end().await, before.saturating_add_signed(moved), "{time}");
    }
}

#[tokio::test]
async fn a_wrong_shift_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "time": "-PT10M" })).await;
    assert!(told.contains("less time left"), "{told}");
    let told = refused(&server, &id, json!({ "time": "+5" })).await;
    assert!(told.contains("adds no duration"), "{told}");
    let told = refused(&server, &id, json!({ "day": "tomorrow", "time": "+PT5M" })).await;
    assert!(told.contains("takes no \"day\""), "{told}");
}

/// A timer due and not rung yet goes on from now.
#[tokio::test]
async fn time_added_to_a_timer_that_ended_is_counted_from_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let now = server.reminders.clock.now_ms();
    server.reminders.state.lock().await.reminders[0].snoozed_until_ms = Some(now - 60_000);
    let (is_error, told) = update(&server, &id, json!({ "time": "+PT5M" })).await;
    assert!(
        !is_error && told.contains("rings today, 2026-12-24 13:12"),
        "{told}"
    );
}

/// The model took the id of a timer that had rung, while the user meant the
/// one that runs.
#[tokio::test]
async fn time_is_not_added_to_a_timer_that_has_rung_but_it_may_ring_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    {
        let mut state = server.reminders.state.lock().await;
        let ends = crate::store::next_ms(&state.reminders[0]).expect("a time");
        state.reminders[0].last_rung_ms = ends;
        state.reminders[0].snoozed_until_ms = None;
    }
    let told = refused(&server, &id, json!({ "time": "+PT5M" })).await;
    assert!(told.contains("already rung"), "{told}");
    let snoozed = snooze(&server, &id, 5).await;
    assert!(!snoozed.0 && snoozed.1.contains("13:12"), "{snoozed:?}");
}

/// « Prolonge », then « cinq minutes », postponed a timer that had twenty
/// minutes left: it rang after five.
#[tokio::test]
async fn a_timer_that_runs_is_not_postponed_from_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let before = server.reminders.state.lock().await.clone();
    let (is_error, told) = snooze(&server, &id, 5).await;
    assert!(is_error && told.contains("+PT5M"), "{told}");
    assert_eq!(*server.reminders.state.lock().await, before);
}

/// What `reminders.snooze` answers about `id`.
async fn snooze(server: &RemindersServer, id: &str, minutes: u32) -> (bool, String) {
    let fields = json!({ "id": id, "minutes": minutes });
    let response = server
        .snooze(arguments(&fields), &CancellationToken::new())
        .await;
    response_text(&response.expect("a tool result"))
}

/// Any reminder moves by what is added; one that repeats is asked about: the
/// next time only, or all of them.
#[tokio::test]
async fn a_reminder_that_is_no_timer_moves_by_what_is_added() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let added = json!({ "time": "+PT10M" });
    let (is_error, told) = update(&server, &id, added.clone()).await;
    assert!(!is_error && told.contains("18:10"), "{told}");
    update(&server, &id, json!({ "repeat": "daily" })).await;
    let told = refused(&server, &id, added).await;
    assert!(told.contains("this reminder repeats"), "{told}");
}

#[tokio::test]
async fn a_date_that_cannot_be_read_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "at": "bientôt" })).await;
    assert!(told.contains("is not a local date and time"), "{told}");
}

#[tokio::test]
async fn a_past_date_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "at": "2026-12-24T09:00" })).await;
    assert!(told.starts_with("nothing was changed"), "{told}");
}
