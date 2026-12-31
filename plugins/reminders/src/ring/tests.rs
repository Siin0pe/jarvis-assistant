//! The notice a reminder rings, its tag, and the notification that carries
//! it to the core.

use jarvis_protocol::{
    HomeLine, HomeOpen, Lang, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PluginNoticeClear,
    PluginNoticeMessage,
};
use serde_json::json;

use super::{
    Arc, CancellationToken, Clock, Due, Duration, FILE_NAME, MAX_SLEEP, NoticeLevel, Reminders,
    SAVE_ERROR_TAG, SCHEDULE_ERROR_TAG, Store, mpsc, notice, notification, schedule, tag,
};
use crate::model::{Reminder, Repeat, parse_at};
use crate::store::NewReminder;

fn due(text: &str) -> Due {
    Due {
        id: "rem-1".into(),
        text: text.into(),
        occurrence_ms: 0,
    }
}

#[test]
fn a_reminder_rings_with_its_two_buttons_and_its_tag() {
    let notice = notice(&due("appeler Paul"));
    assert_eq!(notice.text.get(Lang::Fr), "Rappel : appeler Paul.");
    assert_eq!(notice.text.get(Lang::En), "Reminder: appeler Paul.");
    assert_eq!(notice.level, NoticeLevel::Info);
    assert!(notice.spoken);
    assert_eq!(notice.tag.as_deref(), Some("reminder-rem-1"));
    assert_eq!(notice.actions.len(), 2);
    assert_eq!(notice.actions[0].label.get(Lang::Fr), "C'est fait");
    assert_eq!(notice.actions[0].label.get(Lang::En), "Done");
    assert_eq!(notice.actions[0].tool, "reminders.done");
    assert_eq!(notice.actions[0].arguments, json!({ "id": "rem-1" }));
    assert_eq!(notice.actions[1].label.get(Lang::Fr), "Plus tard");
    assert_eq!(notice.actions[1].label.get(Lang::En), "Later");
    assert_eq!(notice.actions[1].tool, "reminders.snooze");
    assert_eq!(
        notice.actions[1].arguments,
        json!({ "id": "rem-1", "minutes": 10 })
    );
}

#[test]
fn a_text_that_ends_with_a_period_keeps_one() {
    let text = notice(&due("appeler Paul.")).text;
    assert_eq!(text.get(Lang::Fr), "Rappel : appeler Paul.");
    assert_eq!(text.get(Lang::En), "Reminder: appeler Paul.");
}

#[test]
fn the_notifications_use_the_protocol_methods() {
    let shown =
        notification(&PluginNoticeMessage::Show(notice(&due("x")))).expect("a notification");
    assert_eq!(shown.method, PLUGIN_NOTICE_METHOD);
    let clear = notification(&PluginNoticeMessage::Clear(PluginNoticeClear {
        tag: "reminder-rem-1".into(),
    }))
    .expect("a notification");
    assert_eq!(clear.method, PLUGIN_NOTICE_CLEAR_METHOD);
    assert_eq!(clear.params, Some(json!({ "tag": "reminder-rem-1" })));
}

#[test]
fn a_tag_is_the_reminders_own() {
    assert_eq!(tag("rem-7"), "reminder-rem-7");
}

/// A clock that stays where it is.
struct Fixed(u64);

impl Clock for Fixed {
    fn now_ms(&self) -> u64 {
        self.0
    }
}

fn paris(text: &str, first: &str, repeat: Repeat) -> NewReminder {
    NewReminder {
        text: text.into(),
        at: parse_at(first).expect("a date"),
        time_zone: "Europe/Paris".into(),
        repeat,
        days: Vec::new(),
    }
}

#[tokio::test]
async fn reminders_missed_while_off_ring_together_at_the_start_and_are_saved() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    store
        .create(
            paris("appeler Léa", "2026-12-01T09:00:00", Repeat::Once),
            0,
            "rem-1".into(),
        )
        .expect("created");
    store
        .create(
            paris("sortir le linge", "2026-12-02T08:00:00", Repeat::Daily),
            0,
            "rem-2".into(),
        )
        .expect("created");
    store
        .create(
            paris("plus tard", "2026-12-20T08:00:00", Repeat::Once),
            0,
            "rem-3".into(),
        )
        .expect("created");
    store.save(folder.path()).expect("saved");
    let now = u64::try_from(
        "2026-12-10T12:00:00Z"
            .parse::<jiff::Timestamp>()
            .expect("a time")
            .as_millisecond(),
    )
    .expect("after the epoch");

    let reminders = Arc::new(
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened"),
    );
    let (sender, mut notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop.clone()));

    // The two missed ones ring, the one of the 20th does not.
    let mut tags = Vec::new();
    for _ in 0..2 {
        let message = tokio::time::timeout(Duration::from_secs(5), notices.recv())
            .await
            .expect("a notice")
            .expect("open");
        let PluginNoticeMessage::Show(notice) = message else {
            panic!("a notice to show");
        };
        tags.push(notice.tag.expect("a tag"));
    }
    assert_eq!(tags, ["reminder-rem-1", "reminder-rem-2"]);

    // The scheduler saves before it waits for a stop: once it has ended, the
    // two are on disk as rung, and a restart at the same time rings nothing.
    stop.cancel();
    task.await.expect("the scheduler ends");
    let loaded = Store::load(folder.path()).expect("loaded");
    assert_eq!(loaded.due(now).expect("due"), Vec::<Due>::new());
}

/// Two reminders of the 1st and the 2nd, saved in `folder`, and a time after
/// both.
fn two_missed(folder: &std::path::Path) -> u64 {
    let mut store = Store::default();
    store
        .create(
            paris("appeler Léa", "2026-12-01T09:00:00", Repeat::Once),
            0,
            "rem-1".into(),
        )
        .expect("created");
    store
        .create(
            paris("payer le loyer", "2026-12-02T08:00:00", Repeat::Once),
            0,
            "rem-2".into(),
        )
        .expect("created");
    store.save(folder).expect("saved");
    u64::try_from(
        "2026-12-10T12:00:00Z"
            .parse::<jiff::Timestamp>()
            .expect("a time")
            .as_millisecond(),
    )
    .expect("after the epoch")
}

/// A read open at the rename must not make the save fail on Windows: the
/// scheduler saves only after a change, so a failed save would leave the
/// rung reminders unwritten. A reader holding the file through the whole
/// ring makes the race certain.
#[tokio::test]
async fn reminders_rung_while_a_reader_holds_the_file_are_saved() {
    let folder = tempfile::tempdir().expect("a folder");
    let now = two_missed(folder.path());
    let reminders = Arc::new(
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened"),
    );
    let reader = std::fs::File::open(folder.path().join(FILE_NAME)).expect("opened");
    let (sender, mut notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop.clone()));
    for _ in 0..2 {
        tokio::time::timeout(Duration::from_secs(5), notices.recv())
            .await
            .expect("a notice")
            .expect("open");
    }
    // The scheduler saves before it waits for a stop: its end is the signal
    // that the save is over, whatever its pace.
    stop.cancel();
    task.await.expect("the scheduler ends");
    drop(reader);
    let loaded = Store::load(folder.path()).expect("loaded");
    assert_eq!(loaded.due(now).expect("due"), Vec::<Due>::new());
}

#[tokio::test]
async fn a_reminder_is_shown_even_when_its_save_fails() {
    let folder = tempfile::tempdir().expect("a folder");
    let now = two_missed(folder.path());
    let reminders = Arc::new(
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened"),
    );
    // A file takes the folder's place: every save fails from now on (the
    // store would create a missing folder again).
    let path = folder.path().to_path_buf();
    folder.close().expect("removed");
    std::fs::write(&path, b"").expect("a file in its place");
    assert!(reminders.save().await.is_err(), "the save must fail");
    let (sender, mut notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop.clone()));
    for expected in ["reminder-rem-1", "reminder-rem-2"] {
        let message = tokio::time::timeout(Duration::from_secs(5), notices.recv())
            .await
            .expect("a notice, though the save failed")
            .expect("open");
        let PluginNoticeMessage::Show(notice) = message else {
            panic!("a notice to show");
        };
        assert_eq!(notice.tag.as_deref(), Some(expected));
    }
    stop.cancel();
    task.await.expect("the scheduler ends");
    std::fs::remove_file(&path).expect("cleaned up");
}

#[tokio::test]
async fn reminders_not_shown_to_a_client_gone_stay_due() {
    let folder = tempfile::tempdir().expect("a folder");
    let now = two_missed(folder.path());
    let reminders = Arc::new(
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened"),
    );
    // No client reads: the first notice cannot be sent.
    let (sender, notices) = mpsc::channel(8);
    drop(notices);
    let stop = CancellationToken::new();
    schedule(Arc::clone(&reminders), sender, stop).await;
    let loaded = Store::load(folder.path()).expect("loaded");
    assert_eq!(
        loaded.due(now).expect("due").len(),
        2,
        "none shown, none lost"
    );
}

/// The next message that says what comes next, the notices rung aside.
async fn pushed(notices: &mut mpsc::Receiver<PluginNoticeMessage>) -> Option<HomeLine> {
    loop {
        let message = tokio::time::timeout(MAX_SLEEP * 2, notices.recv())
            .await
            .expect("a message")
            .expect("open");
        if let PluginNoticeMessage::Home(home) = message {
            return home.line;
        }
    }
}

/// The scheduler over `store`, saved in a folder of its own.
fn scheduled(
    store: &Store,
    now: u64,
) -> (
    tempfile::TempDir,
    mpsc::Receiver<PluginNoticeMessage>,
    CancellationToken,
) {
    let folder = tempfile::tempdir().expect("a folder");
    store.save(folder.path()).expect("saved");
    let reminders =
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened");
    let (sender, notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    tokio::spawn(schedule(Arc::new(reminders), sender, stop.clone()));
    (folder, notices, stop)
}

#[tokio::test]
async fn the_next_reminder_is_pushed() {
    let mut store = Store::default();
    for (id, text, at) in [
        ("rem-1", "appeler Léa", "2026-12-03T09:00:00"),
        ("rem-2", "payer le loyer", "2026-12-02T08:00:00"),
    ] {
        store
            .create(paris(text, at, Repeat::Once), 0, id.into())
            .expect("created");
    }
    let (_folder, mut notices, stop) = scheduled(&store, 0);
    let next = pushed(&mut notices).await.expect("something to come");
    assert_eq!(next.text.get(Lang::Fr), "payer le loyer");
    assert_eq!(next.open, Some(HomeOpen::Window));
    assert!(next.lead.is_some());
    let expected = "2026-12-02T08:00:00+01:00"
        .parse::<jiff::Timestamp>()
        .expect("a time")
        .as_millisecond();
    assert_eq!(
        i64::try_from(next.until_ms.expect("an end").get()),
        Ok(expected)
    );
    stop.cancel();
}

/// The core may drop a message: what comes next, « nothing » included, is
/// sent again with no change and no reminder to wait for.
#[tokio::test(start_paused = true)]
async fn a_lost_nothing_is_sent_again() {
    let (_folder, mut notices, stop) = scheduled(&Store::default(), 0);
    assert_eq!(pushed(&mut notices).await, None);
    let first = tokio::time::Instant::now();
    assert_eq!(pushed(&mut notices).await, None);
    assert_eq!(first.elapsed(), MAX_SLEEP);
    stop.cancel();
}

fn broken_reminder() -> Reminder {
    Reminder {
        id: "rem-bad".into(),
        text: "secret medical visit".into(),
        at: "2026-12-01T09:00:00".into(),
        time_zone: "Invalid/Zone".into(),
        repeat: Repeat::Once,
        days: Vec::new(),
        created_at_ms: 0,
        last_rung_ms: None,
        snoozed_until_ms: None,
    }
}

#[tokio::test(start_paused = true)]
async fn an_unreadable_reminder_sends_one_error_notice_per_episode_and_keeps_running() {
    let folder = tempfile::tempdir().expect("a folder");
    let reminders =
        Arc::new(Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(0))).expect("opened"));
    reminders
        .state
        .lock()
        .await
        .reminders
        .push(broken_reminder());
    let (sender, mut notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop.clone()));

    let first = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("an error notice")
        .expect("open");
    let PluginNoticeMessage::Show(error) = first else {
        panic!("expected a notice, got {first:?}");
    };
    assert_eq!(error.level, NoticeLevel::Error);
    assert!(error.spoken);
    assert_eq!(error.tag.as_deref(), Some(SCHEDULE_ERROR_TAG));
    assert!(!error.text.get(Lang::En).contains("secret"), "{error:?}");
    assert!(!error.text.get(Lang::Fr).contains("secret"), "{error:?}");

    // Past one retry interval, the same failure episode emits no second notice.
    let second = tokio::time::timeout(MAX_SLEEP + Duration::from_secs(10), notices.recv()).await;
    assert!(second.is_err(), "expected no duplicate notice: {second:?}");

    // Once repaired, the scheduler is still alive, recovers on its next retry
    // and pushes what comes next.
    {
        let mut state = reminders.state.lock().await;
        state.reminders.clear();
        state
            .create(
                paris("appeler Paul", "2026-12-20T09:00:00", Repeat::Once),
                0,
                "rem-ok".into(),
            )
            .expect("created");
    }
    let next = pushed(&mut notices).await.expect("scheduler recovered");
    assert_eq!(next.text.get(Lang::Fr), "appeler Paul");

    // A new failure after recovery sends a new error notice (episode rearmed).
    reminders
        .state
        .lock()
        .await
        .reminders
        .push(broken_reminder());
    reminders.reschedule();
    let again = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("rearmed error notice")
        .expect("open");
    let PluginNoticeMessage::Show(again) = again else {
        panic!("expected an error notice, got {again:?}");
    };
    assert_eq!(again.level, NoticeLevel::Error);
    assert_eq!(again.tag.as_deref(), Some(SCHEDULE_ERROR_TAG));

    stop.cancel();
    task.await.expect("the scheduler ends");
}

#[tokio::test]
async fn a_failed_save_sends_one_error_notice_and_retries_until_it_succeeds() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    store
        .create(
            paris("secret doctor visit", "2026-12-01T09:00:00", Repeat::Once),
            0,
            "rem-1".into(),
        )
        .expect("created");
    store.save(folder.path()).expect("saved");
    let now = u64::try_from(
        "2026-12-10T12:00:00Z"
            .parse::<jiff::Timestamp>()
            .expect("a time")
            .as_millisecond(),
    )
    .expect("after the epoch");
    let reminders = Arc::new(
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened"),
    );
    let path = folder.path().to_path_buf();
    folder.close().expect("removed");
    std::fs::write(&path, b"").expect("a file in its place");

    let (sender, mut notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop.clone()));

    let rung = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("the reminder")
        .expect("open");
    assert!(
        matches!(&rung, PluginNoticeMessage::Show(n) if n.tag.as_deref() == Some("reminder-rem-1")),
        "{rung:?}"
    );

    let error = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("the save error notice")
        .expect("open");
    let PluginNoticeMessage::Show(error) = error else {
        panic!("expected a save error notice, got {error:?}");
    };
    assert_eq!(error.level, NoticeLevel::Error);
    assert!(error.spoken);
    assert_eq!(error.tag.as_deref(), Some(SAVE_ERROR_TAG));
    assert!(!error.text.get(Lang::En).contains("secret"), "{error:?}");
    assert!(!error.text.get(Lang::Fr).contains("secret"), "{error:?}");

    let upcoming = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("upcoming still sent")
        .expect("open");
    assert!(
        matches!(&upcoming, PluginNoticeMessage::Home(home) if home.line.is_none()),
        "{upcoming:?}"
    );

    // Another turn while the save still fails sends no duplicate notice.
    reminders.reschedule();
    let next_turn = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("next turn")
        .expect("open");
    assert!(
        matches!(next_turn, PluginNoticeMessage::Home(_)),
        "expected no duplicate error notice, got {next_turn:?}"
    );

    // Restoring the folder lets the pending save succeed on the next turn
    // even with no due reminder.
    std::fs::remove_file(&path).expect("removed file");
    std::fs::create_dir(&path).expect("restored folder");
    reminders.reschedule();
    let saved_turn = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("turn after restore")
        .expect("open");
    assert!(
        matches!(saved_turn, PluginNoticeMessage::Home(_)),
        "{saved_turn:?}"
    );
    let loaded = Store::load(&path).expect("saved on retry");
    assert_eq!(loaded.due(now).expect("due"), Vec::<Due>::new());

    stop.cancel();
    task.await.expect("the scheduler ends");
    std::fs::remove_dir_all(&path).expect("cleaned up");
}

#[tokio::test]
async fn a_failed_save_still_stops_when_the_client_is_gone() {
    let folder = tempfile::tempdir().expect("a folder");
    let now = two_missed(folder.path());
    let reminders = Arc::new(
        Reminders::open(folder.path().to_path_buf(), Arc::new(Fixed(now))).expect("opened"),
    );
    let path = folder.path().to_path_buf();
    folder.close().expect("removed");
    std::fs::write(&path, b"").expect("a file in its place");

    let (sender, mut notices) = mpsc::channel(1);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop));

    let first = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("first reminder")
        .expect("open");
    assert!(
        matches!(&first, PluginNoticeMessage::Show(n) if n.tag.as_deref() == Some("reminder-rem-1")),
        "{first:?}"
    );
    drop(notices);

    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("scheduler stops when client is gone")
        .expect("task finished cleanly");
    std::fs::remove_file(&path).expect("cleaned up");
}

#[tokio::test(start_paused = true)]
async fn a_schedule_error_still_stops_when_the_client_is_gone() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().to_path_buf();
    let opened = Reminders::open(path, Arc::new(Fixed(0)));
    let reminders = Arc::new(opened.expect("opened"));
    {
        let mut state = reminders.state.lock().await;
        state.reminders.push(broken_reminder());
    }
    let (sender, mut notices) = mpsc::channel(8);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop));

    // Receive the episode's notice so `schedule_failed` is set, then drop the
    // client without cancelling `stop`.
    let first = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("an error notice")
        .expect("open");
    let PluginNoticeMessage::Show(error) = first else {
        panic!("expected an error notice, got {first:?}");
    };
    assert_eq!(error.tag.as_deref(), Some(SCHEDULE_ERROR_TAG));
    drop(notices);

    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("scheduler stops when client is gone")
        .expect("task finished cleanly");
}

#[tokio::test]
async fn a_mark_rung_failure_still_marks_the_other_rung_reminders() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    for (id, text, at) in [
        ("rem-1", "appeler Léa", "2026-12-01T09:00:00"),
        ("rem-2", "payer le loyer", "2026-12-02T08:00:00"),
        ("rem-3", "sortir le linge", "2026-12-03T08:00:00"),
    ] {
        store
            .create(paris(text, at, Repeat::Once), 0, id.into())
            .expect("created");
    }
    store.save(folder.path()).expect("saved");
    let now = u64::try_from(
        "2026-12-10T12:00:00Z"
            .parse::<jiff::Timestamp>()
            .expect("a time")
            .as_millisecond(),
    )
    .expect("after the epoch");
    let path = folder.path().to_path_buf();
    let opened = Reminders::open(path, Arc::new(Fixed(now)));
    let reminders = Arc::new(opened.expect("opened"));

    // Capacity 1 keeps the scheduler blocked sending `rem-2`/`rem-3` after
    // `due` has run and before `mark_rung` runs.
    let (sender, mut notices) = mpsc::channel(1);
    let stop = CancellationToken::new();
    let task = tokio::spawn(schedule(Arc::clone(&reminders), sender, stop.clone()));

    let first = tokio::time::timeout(Duration::from_secs(5), notices.recv())
        .await
        .expect("first reminder")
        .expect("open");
    assert!(
        matches!(&first, PluginNoticeMessage::Show(n) if n.tag.as_deref() == Some("reminder-rem-1")),
        "{first:?}"
    );
    {
        let mut state = reminders.state.lock().await;
        state.reminders[0].time_zone = "Invalid/Zone".into();
    }
    for expected in ["reminder-rem-2", "reminder-rem-3", SCHEDULE_ERROR_TAG] {
        let message = tokio::time::timeout(Duration::from_secs(5), notices.recv())
            .await
            .expect("a notice")
            .expect("open");
        let PluginNoticeMessage::Show(notice) = message else {
            panic!("expected a notice, got {message:?}");
        };
        assert_eq!(notice.tag.as_deref(), Some(expected));
    }

    stop.cancel();
    task.await.expect("the scheduler ends");
    {
        let state = reminders.state.lock().await;
        assert!(state.reminders[1].last_rung_ms.is_some());
        assert!(state.reminders[2].last_rung_ms.is_some());
    }
    let bytes = std::fs::read(folder.path().join(FILE_NAME)).expect("saved");
    let saved: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert!(saved["reminders"][1]["lastRungMs"].is_u64());
    assert!(saved["reminders"][2]["lastRungMs"].is_u64());
}
