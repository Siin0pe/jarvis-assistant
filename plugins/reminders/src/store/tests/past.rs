//! A one-time reminder whose moment has passed.

use super::{Change, NewReminder, RemindersError, Repeat, Store, at, instant, new};

/// A wrong year from the model was confirmed, and never rang.
#[test]
fn a_one_time_reminder_in_the_past_is_refused_with_the_present_date() {
    let now = instant("2026-12-22T20:03:40");
    let mut store = Store::default();
    let error = store
        .create(new("le garage", "2025-01-03T09:00:00"), now, "rem-1".into())
        .expect_err("past")
        .to_string();
    assert!(
        error.contains("2025-01-03 09:00 (UTC+01:00), Friday, which is past"),
        "{error}"
    );
    assert!(error.contains("it is now 2026-12-22 20:03 (UTC+01:00), Tuesday"));
    assert_eq!(store, Store::default());

    // The present minute is not past; a repeat may have started long ago.
    store
        .create(new("tout de suite", "2026-12-22T20:03:00"), now, "a".into())
        .expect("this minute");
    let daily = NewReminder {
        repeat: Repeat::Daily,
        ..new("l'eau", "2025-01-03T09:00:00")
    };
    store.create(daily, now, "b".into()).expect("a repeat");

    let before = store.clone();
    let moved = Change {
        at: Some(at("2024-12-27T09:00:00")),
        ..Change::default()
    };
    assert!(matches!(
        store.update("a", moved, now),
        Err(RemindersError::Past { .. })
    ));
    assert_eq!(store, before);
    // Its text alone changes, whenever it was for.
    let renamed = Change {
        text: Some("rappeler".into()),
        ..Change::default()
    };
    store
        .update("a", renamed, instant("2027-01-01T00:00:00"))
        .expect("renamed");
}
