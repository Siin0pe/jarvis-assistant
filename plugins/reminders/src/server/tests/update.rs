//! `reminders.update`: a timer whose duration changes is counted again from
//! now, and a change refused or unreadable leaves it running (JAR-636).

use jarvis_protocol::PluginNoticeMessage;

use super::*;

/// The server at 13:07 with one reminder, made from the words the user said,
/// and the reminder's id.
async fn with_reminder(dir: &tempfile::TempDir, words: [&str; 4]) -> (RemindersServer, String) {
    let server = afternoon(dir);
    let (refused, told) = said(&server, words).await;
    assert!(!refused, "{told}");
    let id = {
        let state = server.reminders.state.lock().await;
        state.reminders[0].id.clone()
    };
    (server, id)
}

/// A timer of ten minutes, due at 13:17.
async fn with_timer(dir: &tempfile::TempDir) -> (RemindersServer, String) {
    with_reminder(dir, ["", "dix minutes", "Minuteur", ""]).await
}

/// A reminder for the next day at 18:00.
async fn with_garage(dir: &tempfile::TempDir) -> (RemindersServer, String) {
    with_reminder(dir, ["demain", "à 18 h", "le garage", TOMORROW]).await
}

/// What `reminders.update` answers to `fields` about `id`.
async fn update(server: &RemindersServer, id: &str, mut fields: Value) -> (bool, String) {
    fields["id"] = json!(id);
    let response = server
        .update(arguments(&fields), &CancellationToken::new())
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
    let (is_error, told) = update(
        &server,
        &id,
        json!({ "daySaid": "", "timeSaid": "cinq minutes", "at": TOMORROW }),
    )
    .await;
    assert!(!is_error, "{told}");
    assert!(
        told.contains("now « Minuteur » (once), next 2026-12-24 13:12"),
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
    let (is_error, told) = update(&server, &id, json!({ "timeSaid": "cinq minutes" })).await;
    assert!(!is_error, "{told}");
    let closed = std::iter::from_fn(|| receiver.try_recv().ok()).any(|message| {
        matches!(message, PluginNoticeMessage::Clear(clear) if clear.tag == ring::tag(&id))
    });
    assert!(closed);
}

#[tokio::test]
async fn a_duration_with_no_unit_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "timeSaid": "dix", "at": TOMORROW })).await;
    assert!(
        told.starts_with("nothing was changed: the user gave a number alone"),
        "{told}"
    );
}

#[tokio::test]
async fn a_duration_that_cannot_be_read_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "timeSaid": "un petit moment" })).await;
    assert!(
        told.starts_with("nothing was changed: timeSaid gives no delay"),
        "{told}"
    );
}

#[tokio::test]
async fn time_added_to_a_timer_is_not_counted_from_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    for words in ["cinq minutes de plus", "rajoute cinq minutes"] {
        let fields = json!({ "timeSaid": words, "at": "2026-12-24T13:22" });
        let told = refused(&server, &id, fields).await;
        assert!(
            told.starts_with("nothing was changed: timeSaid adds or removes time"),
            "{told}"
        );
    }
    let fields = json!({ "timeSaid": "", "at": "2026-12-24T13:22" });
    let (is_error, told) = update(&server, &id, fields).await;
    assert!(!is_error, "{told}");
    assert!(told.contains("next 2026-12-24 13:22"), "{told}");
}

#[tokio::test]
async fn an_hour_with_no_date_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "timeSaid": "à 18 h" })).await;
    assert!(
        told.starts_with("nothing was changed: the new date is missing"),
        "{told}"
    );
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

#[tokio::test]
async fn a_date_on_another_weekday_than_said_leaves_the_reminder_as_it_was() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let fields =
        json!({ "daySaid": "vendredi", "timeSaid": "à 9 heures", "at": "2026-12-26T09:00" });
    let told = refused(&server, &id, fields).await;
    assert!(told.starts_with("nothing was changed"), "{told}");
}

#[tokio::test]
async fn words_alone_do_not_move_a_reminder_that_is_no_timer() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let told = refused(&server, &id, json!({ "timeSaid": "dans dix minutes" })).await;
    assert!(
        told.starts_with("nothing was changed: the new date is missing"),
        "{told}"
    );
}

#[tokio::test]
async fn a_new_repeat_with_a_new_time_and_no_date_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let fields = json!({ "repeat": "daily", "timeSaid": "à 8 heures" });
    let told = refused(&server, &id, fields).await;
    assert!(
        told.starts_with("nothing was changed: the new date is missing"),
        "{told}"
    );
    let (is_error, told) = update(&server, &id, json!({ "repeat": "daily" })).await;
    assert!(!is_error, "{told}");
}

#[tokio::test]
async fn a_reminder_that_is_no_timer_takes_the_date_written() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let (is_error, told) = update(
        &server,
        &id,
        json!({ "daySaid": "", "timeSaid": "dans dix minutes", "at": "2026-12-24T19:00" }),
    )
    .await;
    assert!(!is_error, "{told}");
    assert!(told.contains("next 2026-12-24 19:00"), "{told}");
    assert!(!told.contains("list nothing"), "{told}");
}

/// A change takes an empty day for no day: moving to a later day stays allowed.
#[tokio::test]
async fn an_hour_with_an_empty_day_may_move_to_a_later_day() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let fields = json!({ "daySaid": "", "timeSaid": "à 15 heures", "at": "2026-12-26T15:00" });
    let (is_error, told) = update(&server, &id, fields).await;
    assert!(!is_error, "{told}");
}
