//! The reminders file: a round trip, a crash-safe write, and what a file this
//! build cannot use refuses.

use std::fs;

use jiff::civil::DateTime;
use serde_json::json;

use super::file::FILE_NAME;
use super::{Change, DayName, NewReminder, RemindersError, Repeat, Store, model};
use crate::model::{MAX_TEXT_CHARS, parse_at};

mod near;
mod past;
mod wanted;

/// The first occurrence of a reminder in `Europe/Paris`.
fn at(text: &str) -> DateTime {
    parse_at(text).expect("a date")
}

/// `text` in `Europe/Paris`, in milliseconds since the Unix epoch.
fn instant(text: &str) -> u64 {
    let zone = jiff::tz::TimeZone::get("Europe/Paris").expect("a zone");
    u64::try_from(
        at(text)
            .to_zoned_datetime(zone)
            .expect("a zoned date")
            .timestamp()
            .as_millisecond(),
    )
    .expect("after the epoch")
}

/// A one-time reminder.
fn new(text: &str, first: &str) -> NewReminder {
    NewReminder {
        text: text.into(),
        at: at(first),
        time_zone: "Europe/Paris".into(),
        repeat: Repeat::Once,
        days: Vec::new(),
    }
}

#[test]
fn an_empty_folder_has_no_reminder() {
    let folder = tempfile::tempdir().expect("a folder");
    assert_eq!(
        Store::load(folder.path()).expect("loaded"),
        Store::default()
    );
}

#[test]
fn a_reminder_written_is_read_back() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    store
        .create(
            new("appeler Paul", "2026-12-10T09:00:00"),
            0,
            "rem-1".into(),
        )
        .expect("created");
    store.save(folder.path()).expect("saved");
    let loaded = Store::load(folder.path()).expect("loaded");
    assert_eq!(loaded, store);
    // The write leaves the file alone in its folder, no temporary file.
    let names: Vec<String> = fs::read_dir(folder.path())
        .expect("listed")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, [FILE_NAME]);
}

/// A save replaces `reminders.json` while a reader holds it open: on Windows
/// `NamedTempFile::persist` (`MoveFileExW`) is refused there, access denied,
/// and the scheduler would leave its rung reminders unsaved.
#[test]
fn a_save_replaces_the_file_while_a_reader_holds_it() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    store.save(folder.path()).expect("saved");
    let reader = fs::File::open(folder.path().join(FILE_NAME)).expect("opened");
    store
        .create(
            new("appeler Paul", "2026-12-10T09:00:00"),
            0,
            "rem-1".into(),
        )
        .expect("created");
    store
        .save(folder.path())
        .expect("saved while a reader holds the file");
    drop(reader);
    assert_eq!(Store::load(folder.path()).expect("loaded"), store);
    let names: Vec<String> = fs::read_dir(folder.path())
        .expect("listed")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, [FILE_NAME], "no temporary file left");
}

#[test]
fn a_file_of_another_version_is_refused() {
    let folder = tempfile::tempdir().expect("a folder");
    fs::write(
        folder.path().join(FILE_NAME),
        json!({ "version": 2, "reminders": [] }).to_string(),
    )
    .expect("written");
    assert!(matches!(
        Store::load(folder.path()),
        Err(RemindersError::Version { found: 2, .. })
    ));
}

#[test]
fn an_unreadable_file_is_refused_without_quoting_it() {
    let folder = tempfile::tempdir().expect("a folder");
    fs::write(
        folder.path().join(FILE_NAME),
        r#"{"version": 1, "reminders": [ {"id": "x", "secret": "contrat" } ]}"#,
    )
    .expect("written");
    let error = Store::load(folder.path()).expect_err("refused");
    assert!(matches!(
        error,
        RemindersError::Unreadable {
            kind: serde_json::error::Category::Data,
            ..
        }
    ));
    assert!(!error.to_string().contains("contrat"), "{error}");
}

#[test]
fn a_reminder_the_build_cannot_use_is_refused() {
    let folder = tempfile::tempdir().expect("a folder");
    let reminder = json!({
        "id": "rem-1",
        "text": "x",
        "at": "demain",
        "timeZone": "Europe/Paris",
        "repeat": "once",
        "days": [],
        "createdAtMs": 0
    });
    fs::write(
        folder.path().join(FILE_NAME),
        json!({ "version": 1, "reminders": [reminder] }).to_string(),
    )
    .expect("written");
    assert!(matches!(
        Store::load(folder.path()),
        Err(RemindersError::Stored { .. })
    ));
}

#[test]
fn one_id_held_twice_is_refused() {
    let folder = tempfile::tempdir().expect("a folder");
    let reminder = json!({
        "id": "rem-1",
        "text": "x",
        "at": "2026-12-10T09:00:00",
        "timeZone": "Europe/Paris",
        "repeat": "once",
        "days": [],
        "createdAtMs": 0
    });
    fs::write(
        folder.path().join(FILE_NAME),
        json!({ "version": 1, "reminders": [reminder.clone(), reminder] }).to_string(),
    )
    .expect("written");
    assert!(matches!(
        Store::load(folder.path()),
        Err(RemindersError::Stored { .. })
    ));
}

#[test]
fn a_text_over_the_notice_limit_is_refused() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    let error = store
        .create(
            new(&"a".repeat(MAX_TEXT_CHARS + 1), "2026-12-10T09:00:00"),
            0,
            "rem-1".into(),
        )
        .expect_err("refused");
    assert!(matches!(error, RemindersError::BadText { .. }));
    assert_eq!(store.reminders, Vec::new());
    store.save(folder.path()).expect("an empty file");
}

#[test]
fn a_due_reminder_rings_once_and_keeps_its_next_occurrence() {
    let mut store = Store::default();
    let mut repeating = new("sortir le linge", "2026-12-10T09:00:00");
    repeating.repeat = Repeat::Daily;
    store.create(repeating, 0, "rem-1".into()).expect("created");
    let now = instant("2026-12-10T12:00:00");
    let due = store.due(now).expect("due");
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].id, "rem-1");
    store.mark_rung(&due[0], now).expect("rung");
    assert_eq!(store.due(now).expect("due"), Vec::new());
    let next = store.reminders[0]
        .next_after(store.reminders[0].last_rung_ms)
        .expect("after")
        .expect("a daily reminder");
    assert_eq!(store.reminders[0].last_rung_ms, Some(now));
    assert!(next > now);
}

#[test]
fn a_repeating_reminder_missed_for_days_rings_once() {
    let mut store = Store::default();
    let mut repeating = new("sortir le linge", "2026-12-01T09:00:00");
    repeating.repeat = Repeat::Daily;
    store.create(repeating, 0, "rem-1".into()).expect("created");
    let now = instant("2026-12-10T12:00:00");
    let due = store.due(now).expect("due");
    assert_eq!(due.len(), 1);
    store.mark_rung(&due[0], now).expect("rung");
    assert_eq!(store.due(now).expect("due"), Vec::new());
    let next = store.next_up().expect("a next occurrence").expect("one");
    assert_eq!(next.at_ms, instant("2026-12-11T09:00:00"));
}

#[test]
fn a_snooze_comes_before_the_schedule_and_a_done_closes_it() {
    let mut store = Store::default();
    store
        .create(
            new("appeler Paul", "2026-12-10T09:00:00"),
            0,
            "rem-1".into(),
        )
        .expect("created");
    let now = instant("2026-12-10T09:01:00");
    store.snooze("rem-1", 10, now).expect("snoozed");
    let until = now + 10 * 60_000;
    assert_eq!(store.reminders[0].snoozed_until_ms, Some(until));
    // The schedule's occurrence is replaced by the snooze, which is not due
    // yet.
    assert_eq!(store.due(now).expect("due"), Vec::new());
    let due = store.due(until).expect("due");
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].occurrence_ms, until);
    store.done("rem-1", until).expect("done");
    assert_eq!(store.reminders, Vec::new());
}

#[test]
fn a_mark_after_a_change_leaves_the_change_alone() {
    let mut store = Store::default();
    store
        .create(
            new("appeler Paul", "2026-12-10T09:00:00"),
            0,
            "rem-1".into(),
        )
        .expect("created");
    let due = store.due(u64::MAX).expect("due");
    let now = instant("2026-12-10T09:00:30");
    store.snooze("rem-1", 10, now).expect("snoozed");
    store.mark_rung(&due[0], now).expect("marked");
    assert_eq!(store.reminders[0].last_rung_ms, None);
    assert_eq!(store.reminders[0].snoozed_until_ms, Some(now + 600_000));
}

#[test]
fn an_update_says_the_old_and_the_new_reminder() {
    let mut store = Store::default();
    let mut repeating = new("sortir le linge", "2026-12-10T09:00:00");
    repeating.repeat = Repeat::Daily;
    store.create(repeating, 0, "rem-1".into()).expect("created");
    let said = store
        .update(
            "rem-1",
            Change {
                at: Some(at("2026-12-10T10:30:00")),
                ..Change::default()
            },
            0,
        )
        .expect("changed");
    assert_eq!(
        said,
        "Reminder updated: was « sortir le linge » (every day), rings 2026-12-10 09:00 (UTC+01:00), Thursday; now « sortir le linge » (every day), rings 2026-12-10 10:30 (UTC+01:00), Thursday."
    );
}

#[test]
fn changing_the_time_keeps_the_text_and_the_repeat() {
    let mut store = Store::default();
    let mut repeating = new("appeler Paul", "2026-12-10T09:00:00");
    repeating.repeat = Repeat::Weekly;
    repeating.days = vec![DayName::Monday, DayName::Thursday];
    store.create(repeating, 0, "rem-1".into()).expect("created");
    store
        .update(
            "rem-1",
            Change {
                at: Some(at("2026-12-10T10:30:00")),
                ..Change::default()
            },
            0,
        )
        .expect("changed");
    let reminder = &store.reminders[0];
    assert_eq!(reminder.text, "appeler Paul");
    assert_eq!(reminder.start().expect("a date"), at("2026-12-10T10:30:00"));
    assert_eq!(reminder.repeat, Repeat::Weekly);
    assert_eq!(reminder.days, [DayName::Monday, DayName::Thursday]);
}

#[test]
fn an_update_of_an_unknown_id_names_it() {
    let mut store = Store::default();
    let error = store
        .update(
            "rem-9",
            Change {
                text: Some("appeler Paul".into()),
                ..Change::default()
            },
            0,
        )
        .expect_err("refused");
    assert!(matches!(&error, RemindersError::Unknown(id) if id == "rem-9"));
    assert_eq!(error.to_string(), "no reminder has the id \"rem-9\"");
    assert_eq!(store.reminders, Vec::new());
}

#[test]
fn a_refused_update_leaves_the_reminder_as_it_was() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut store = Store::default();
    let mut repeating = new("appeler Paul", "2026-12-10T09:00:00");
    repeating.repeat = Repeat::Daily;
    store.create(repeating, 0, "rem-1".into()).expect("created");
    store.save(folder.path()).expect("saved");
    let before = store.clone();
    let path = folder.path().join(FILE_NAME);
    let saved = fs::read(&path).expect("the file");

    let empty = store
        .update(
            "rem-1",
            Change {
                text: Some("   ".into()),
                at: Some(at("2026-12-11T10:00:00")),
                repeat: Some(Repeat::Yearly),
                ..Change::default()
            },
            0,
        )
        .expect_err("an empty text is refused");
    assert!(matches!(empty, RemindersError::BadText { .. }), "{empty}");
    assert_eq!(store, before);
    assert_eq!(Store::load(folder.path()).expect("loaded"), before);
    assert_eq!(fs::read(&path).expect("the file"), saved);

    let zone = store
        .update(
            "rem-1",
            Change {
                text: Some("appeler Marie".into()),
                time_zone: Some("Mars/Olympus".into()),
                ..Change::default()
            },
            0,
        )
        .expect_err("an unknown time zone is refused");
    assert!(matches!(zone, RemindersError::Invalid(_)), "{zone}");
    assert_eq!(store, before);
    assert_eq!(Store::load(folder.path()).expect("loaded"), before);
    assert_eq!(fs::read(&path).expect("the file"), saved);
}

#[test]
fn a_new_date_repairs_a_reminder_whose_occurrence_cannot_be_told() {
    let mut store = Store::default();
    let call = new("appeler Paul", "2026-12-10T09:00:00");
    store.create(call, 0, "rem-1".into()).expect("created");
    store.reminders[0].snoozed_until_ms = Some(u64::MAX);
    store
        .list(0)
        .expect_err("the snooze is past the clock's range");
    let change = Change {
        at: Some(at("2026-12-10T10:30:00")),
        ..Change::default()
    };
    assert_eq!(
        store.update("rem-1", change, 0).expect("repaired"),
        "Reminder updated: was « appeler Paul » (the date cannot be used: after the clock's range); now « appeler Paul » (once), rings 2026-12-10 10:30 (UTC+01:00), Thursday."
    );
    store.list(0).expect("listed again");
}

#[test]
fn a_date_before_the_epoch_is_refused_and_not_kept() {
    let mut store = Store::default();
    let call = new("appeler Paul", "2026-12-10T09:00:00");
    store.create(call, 0, "rem-1".into()).expect("created");
    let before = store.clone();
    let change = Change {
        at: Some(at("1960-01-01T09:00:00")),
        ..Change::default()
    };
    store.update("rem-1", change, 0).expect_err("refused");
    assert_eq!(store, before);
}

#[test]
fn an_update_of_the_schedule_starts_the_reminder_anew() {
    let mut store = Store::default();
    let mut repeating = new("sortir le linge", "2026-12-10T09:00:00");
    repeating.repeat = Repeat::Daily;
    store.create(repeating, 0, "rem-1".into()).expect("created");
    let due = store.due(9_000_000_000_000).expect("due");
    store.mark_rung(&due[0], 9_000_000_000_000).expect("rung");
    store
        .update(
            "rem-1",
            Change {
                text: Some("sortir le linge, puis le plier".into()),
                ..Change::default()
            },
            0,
        )
        .expect("changed");
    assert!(store.reminders[0].last_rung_ms.is_some());
    store
        .update(
            "rem-1",
            Change {
                at: Some(at("2026-12-11T09:00:00")),
                ..Change::default()
            },
            0,
        )
        .expect("rescheduled");
    assert_eq!(store.reminders[0].last_rung_ms, None);
    assert_eq!(store.reminders[0].snoozed_until_ms, None);
}

#[test]
fn an_unknown_id_is_named() {
    let mut store = Store::default();
    assert!(matches!(
        store.cancel("rem-9"),
        Err(RemindersError::Unknown(id)) if id == "rem-9"
    ));
    assert!(matches!(
        store.done("rem-9", 0),
        Err(RemindersError::Unknown(_))
    ));
    assert!(matches!(
        store.snooze("rem-9", 10, 0),
        Err(RemindersError::Unknown(_))
    ));
}

#[test]
fn a_list_says_when_each_rings() {
    let mut store = Store::default();
    store
        .create(
            new("appeler Paul", "2026-12-10T09:00:00"),
            0,
            "rem-1".into(),
        )
        .expect("created");
    let listed = store.list(0).expect("listed");
    assert!(listed.contains("rem-1"), "{listed}");
    assert!(listed.contains("appeler Paul"), "{listed}");
    assert!(
        listed.contains("2026-12-10 09:00 (UTC+01:00), Thursday"),
        "{listed}"
    );
    assert_eq!(Store::default().list(0).expect("empty"), "No reminder.");
}

/// A file written before the plugin stopped reading the user's words (JAR-848):
/// every reminder and timer in it is kept, as it was.
#[test]
fn every_reminder_and_timer_of_a_saved_file_is_kept() {
    let dir = tempfile::tempdir().expect("tempdir");
    let saved = serde_json::json!({
        "version": 1,
        "reminders": [
            {
                "id": "timer", "text": "Minuteur", "at": "2026-12-24T13:17:00",
                "timeZone": "Europe/Paris", "repeat": "once", "days": [], "createdAtMs": 1,
                "lastRungMs": null, "snoozedUntilMs": null
            },
            {
                "id": "postponed", "text": "appeler Alex", "at": "2026-12-20T09:00:00",
                "timeZone": "Europe/Paris", "repeat": "once", "days": [], "createdAtMs": 2,
                "lastRungMs": 1_797_753_600_000_u64, "snoozedUntilMs": 1_798_200_000_000_u64
            },
            {
                "id": "weekly", "text": "les plantes", "at": "2026-12-21T19:00:00",
                "timeZone": "Europe/Paris", "repeat": "weekly", "days": ["monday", "thursday"],
                "createdAtMs": 3, "lastRungMs": null, "snoozedUntilMs": null
            }
        ]
    });
    let path = dir.path().join("reminders.json");
    std::fs::write(&path, saved.to_string()).expect("written");
    let store = Store::load(dir.path()).expect("read");
    store.save(dir.path()).expect("saved");
    let kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("JSON");
    assert_eq!(kept, saved);
}
