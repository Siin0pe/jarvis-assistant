//! The notice a reminder rings, its tag, and the notification that carries
//! it to the core.

use jarvis_protocol::{
    PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PluginNoticeClear, PluginNoticeMessage,
};
use serde_json::json;

use super::*;
use crate::model::{Repeat, parse_at};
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
    assert_eq!(notice.text.fr, "Rappel : appeler Paul.");
    assert_eq!(notice.text.en, "Reminder: appeler Paul.");
    assert_eq!(notice.level, NoticeLevel::Info);
    assert!(notice.spoken);
    assert_eq!(notice.tag.as_deref(), Some("reminder-rem-1"));
    assert_eq!(notice.actions.len(), 2);
    assert_eq!(notice.actions[0].label.fr, "C'est fait");
    assert_eq!(notice.actions[0].label.en, "Done");
    assert_eq!(notice.actions[0].tool, "reminders.done");
    assert_eq!(notice.actions[0].arguments, json!({ "id": "rem-1" }));
    assert_eq!(notice.actions[1].label.fr, "Plus tard");
    assert_eq!(notice.actions[1].label.en, "Later");
    assert_eq!(notice.actions[1].tool, "reminders.snooze");
    assert_eq!(
        notice.actions[1].arguments,
        json!({ "id": "rem-1", "minutes": 10 })
    );
}

#[test]
fn a_text_that_ends_with_a_period_keeps_one() {
    let text = notice(&due("appeler Paul.")).text;
    assert_eq!(text.fr, "Rappel : appeler Paul.");
    assert_eq!(text.en, "Reminder: appeler Paul.");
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

/// The CI failure of JAR-259: the test read `reminders.json` in a loop while
/// the scheduler saved, a read open at the rename made the save fail on
/// Windows, and the scheduler, which saves only after a change, never wrote
/// the rung reminders. A reader holding the file through the whole ring
/// makes the race certain.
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
