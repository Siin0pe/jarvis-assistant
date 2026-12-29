//! `reminders.update`: a timer whose duration changes is counted again from
//! now, and a change refused or unreadable leaves it running (JAR-636).

use jarvis_protocol::PluginNoticeMessage;

use super::{
    COUNTED_FROM_ITS_END, COUNTED_FROM_NOW, CancellationToken, Map, NOTICES_KEPT, RemindersServer,
    TOMORROW, Value, afternoon, arguments, json, mpsc, response_text, ring, said,
};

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
    let (is_error, told) = update(
        &server,
        &id,
        json!({ "daySaid": "", "timeSaid": "cinq minutes", "at": TOMORROW }),
    )
    .await;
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
        told.starts_with("nothing was changed: the length the user gave is not a single clear one"),
        "{told}"
    );
}

/// A change reads the words a creation does (JAR-526).
#[tokio::test]
async fn a_new_duration_in_everyday_words_is_read_or_refused_as_at_creation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    for words in ["quelques minutes", "dix voire quinze minutes"] {
        let told = refused(&server, &id, json!({ "timeSaid": words, "at": TOMORROW })).await;
        assert!(told.contains("not a single clear one"), "{words}: {told}");
    }
    for (words, rings) in [
        ("plutôt une vingtaine de minutes stp", "13:27"),
        ("1,5 heure", "14:37"),
        ("à 5 petites minutes", "13:12"),
        ("passe-le à 15 minutes", "13:22"),
        ("passe le minuteur de 30 à 15 minutes", "13:22"),
        ("5 minutes au lieu de 30 minutes", "13:12"),
        ("réduis le minuteur à 5 minutes", "13:12"),
    ] {
        let fields = json!({ "timeSaid": words, "at": TOMORROW });
        let (is_error, told) = update(&server, &id, fields).await;
        assert!(!is_error, "{words}: {told}");
        assert!(
            told.contains(&format!("rings today, 2026-12-24 {rings}")),
            "{told}"
        );
    }
}

/// « Rajoute cinq minutes » gave 4.0 to 4.7: the model read the end to the
/// minute. Its date is not taken any more.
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
    for (words, minutes) in [
        ("rajoute cinq minutes", 5),
        ("cinq minutes de plus", 5),
        ("prolonge le minuteur de 5 minutes", 5),
        ("extend the timer by 5 minutes", 5),
        ("enlève 2 minutes", -2),
        ("rajoute 1 heure", 60),
        ("enlève 90 secondes", 0),
    ] {
        let before = end().await;
        let fields = json!({ "timeSaid": words, "at": "2026-12-24T13:22" });
        let (is_error, told) = update(&server, &id, fields).await;
        assert!(!is_error, "{words}: {told}");
        assert!(told.ends_with(COUNTED_FROM_ITS_END), "{told}");
        let moved = if minutes == 0 {
            -90_000
        } else {
            minutes * 60_000
        };
        assert_eq!(end().await, before.saturating_add_signed(moved), "{words}");
    }
}

#[tokio::test]
async fn more_time_than_is_left_is_not_taken_off() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let told = refused(&server, &id, json!({ "timeSaid": "enlève 10 minutes" })).await;
    assert!(told.contains("less time left"), "{told}");
    let told = refused(&server, &id, json!({ "timeSaid": "prolonge-le" })).await;
    assert!(told.contains("does not say clearly how much"), "{told}");
}

/// A timer due and not rung yet, or just rung, goes on from now.
#[tokio::test]
async fn time_added_to_a_timer_that_ended_is_counted_from_now() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let now = server.reminders.clock.now_ms();
    server.reminders.state.lock().await.reminders[0].snoozed_until_ms = Some(now - 60_000);
    let (is_error, told) = update(&server, &id, json!({ "timeSaid": "rajoute 5 minutes" })).await;
    assert!(
        !is_error && told.contains("rings today, 2026-12-24 13:12"),
        "{told}"
    );
}

/// The model took the id of a timer that had rung, and started it again while
/// the user meant the one that runs. The window, which gives no words, may.
#[tokio::test]
async fn a_timer_that_has_rung_is_not_changed_but_may_ring_again() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    {
        let mut state = server.reminders.state.lock().await;
        let ends = crate::store::next_ms(&state.reminders[0]).expect("a time");
        state.reminders[0].last_rung_ms = ends;
        state.reminders[0].snoozed_until_ms = None;
    }
    for fields in [
        json!({ "timeSaid": "rajoute 5 minutes" }),
        json!({ "timeSaid": "5 minutes" }),
        json!({ "daySaid": "", "at": "2026-12-24T13:20" }),
    ] {
        let told = refused(&server, &id, fields).await;
        assert!(told.contains("already rung"), "{told}");
    }
    let by_window = json!({ "at": "2026-12-24T13:20" });
    let state = server.reminders.state.lock().await.clone();
    let (is_error, told) = update(&server, &id, by_window).await;
    assert!(!is_error, "{told}");
    // Rung as before.
    *server.reminders.state.lock().await = state;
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
    assert!(is_error && told.contains("rajoute 5 minutes"), "{told}");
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

/// « À demain, une heure plus tard » gives a day: it is no time added to today.
#[tokio::test]
async fn time_added_beside_a_day_is_a_new_date() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    let words = json!({ "daySaid": "demain", "timeSaid": "rajoute 60 minutes" });
    let told = refused(&server, &id, words).await;
    assert!(told.contains("a new day"), "{told}");
}

/// Any reminder moves by what is added; one that repeats is asked about: the
/// next time only, or all of them.
#[tokio::test]
async fn a_reminder_that_is_no_timer_moves_by_what_is_added() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let words = json!({ "timeSaid": "repousse le rappel de 10 minutes" });
    let (is_error, told) = update(&server, &id, words.clone()).await;
    assert!(!is_error && told.contains("18:10"), "{told}");
    update(&server, &id, json!({ "repeat": "daily" })).await;
    let told = refused(&server, &id, words).await;
    assert!(told.contains("this reminder repeats"), "{told}");
}

#[tokio::test]
async fn an_hour_with_no_date_leaves_the_timer_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_timer(&dir).await;
    for words in ["à 18 h", "à 18:30", "jusqu'à 18:30", "at 6:30 pm"] {
        let told = refused(&server, &id, json!({ "timeSaid": words })).await;
        assert!(
            told.starts_with("nothing was changed: the new date is missing"),
            "{words}: {told}"
        );
    }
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
    let fields = json!({ "daySaid": "vendredi prochain", "timeSaid": "à 9 heures", "at": "2026-12-26T09:00" });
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
    assert!(told.contains("rings today, 2026-12-24 19:00"), "{told}");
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

#[tokio::test]
async fn a_reminder_moved_to_a_weekday_takes_the_day_the_plugin_counts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let fields = json!({ "daySaid": "samedi", "timeSaid": "à 9 h", "at": "2026-12-28T09:00" });
    let (is_error, told) = update(&server, &id, fields).await;
    assert!(!is_error, "{told}");
    assert!(told.contains("2026-12-26 09:00"), "{told}");
}

/// « Décale le loyer à 10 heures » moved Friday's reminder to today.
#[tokio::test]
async fn an_hour_alone_never_brings_a_reminder_to_an_earlier_day() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (server, id) = with_garage(&dir).await;
    let friday = json!({ "daySaid": "vendredi", "timeSaid": "à 9 h", "at": "2026-12-25T09:00" });
    assert!(!update(&server, &id, friday).await.0);
    for words in [
        json!({ "at": "2026-12-24T20:00" }),
        json!({ "daySaid": "", "timeSaid": "à 20 heures", "at": "2026-12-24T20:00" }),
    ] {
        let told = refused(&server, &id, words).await;
        assert!(told.contains("is on 2026-12-25"), "{told}");
    }
    for words in [
        json!({ "at": "2026-12-25T10:00" }),
        json!({ "daySaid": "", "timeSaid": "à 11 heures", "at": "2026-12-25T11:00" }),
        json!({ "daySaid": "aujourd'hui", "timeSaid": "à 20 heures", "at": "2026-12-24T20:00" }),
    ] {
        let (is_error, told) = update(&server, &id, words).await;
        assert!(!is_error, "{told}");
    }
}
