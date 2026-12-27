//! « today » and « tomorrow » before a reminder's date.

use super::{Change, RemindersError, Store, at, instant, new};

/// The model said « demain » of a reminder postponed by ten minutes. Before it
/// rings, ten minutes from now would bring it forward: refused.
#[test]
fn a_reminder_of_tomorrow_is_postponed_once_it_rang_and_said_today() {
    let now = instant("2026-12-24T13:11:00");
    let mut store = Store::default();
    let created = store
        .create(new("le garage", "2026-12-25T18:00:00"), now, "a".into())
        .expect("created");
    assert!(created.ends_with("rings tomorrow, 2026-12-25 18:00 (UTC+01:00), Friday."));

    let early = store.snooze("a", 10, now);
    assert!(matches!(early, Err(RemindersError::NotRung)), "{early:?}");
    let now = instant("2026-12-25T18:01:00");
    let snoozed = store.snooze("a", 10, now).expect("postponed");
    let today = "today, 2026-12-25 18:11 (UTC+01:00), Friday";
    assert!(snoozed.contains(today), "{snoozed}");
    let listed = store.list(now).expect("listed");
    assert!(
        listed.contains(&format!("postponed to {today}")),
        "{listed}"
    );
    // The next day, the same reminder is no longer today's.
    let later = store
        .list(instant("2026-12-26T09:00:00"))
        .expect("listed again");
    assert!(!later.contains("today"), "{later}");
}

#[test]
fn a_reminder_further_away_has_its_weekday_alone() {
    let now = instant("2026-12-24T23:59:00");
    let mut store = Store::default();
    let created = store
        .create(new("le garage", "2026-12-26T00:01:00"), now, "a".into())
        .expect("created");
    assert!(created.ends_with("(UTC+01:00), Saturday."), "{created}");
}

/// The night the clocks go back, 02:05 comes twice: a delay ends at the one
/// it was counted to, and is not refused as past.
#[test]
fn a_delay_ends_at_the_right_one_of_two_hours() {
    // 2026-10-25, 02:55 in summer time; ten minutes later it is 02:05 again.
    let now = 1_792_889_700_000;
    let ends = now + 600_000;
    let mut store = Store::default();
    let instant = jiff::Timestamp::from_millisecond(1_792_890_300_000).expect("in range");
    let created = store
        .create_at(
            new("Minuteur", "2026-10-25T02:05:00"),
            instant,
            now,
            "a".into(),
        )
        .expect("created");
    assert!(
        created.contains("2026-10-25 02:05 (UTC+01:00)"),
        "{created}"
    );
    let next = store.next_up().expect("due");
    assert_eq!(next.map(|next| next.at_ms.get()), Some(ends));
}

/// The same night, for a timer counted again.
#[test]
fn a_changed_delay_ends_at_the_right_one_of_two_hours() {
    let now = 1_792_889_700_000;
    let ends = now + 600_000;
    let mut store = Store::default();
    store
        .create(new("Minuteur", "2026-10-25T03:00:00"), now, "a".into())
        .expect("created");
    let change = Change {
        at: Some(at("2026-10-25T02:05:00")),
        ..Change::default()
    };
    let instant = jiff::Timestamp::from_millisecond(1_792_890_300_000).expect("in range");
    let changed = store.update_at("a", change, instant, now).expect("changed");
    assert!(
        changed.contains("2026-10-25 02:05 (UTC+01:00)"),
        "{changed}"
    );
    let next = store.next_up().expect("due");
    assert_eq!(next.map(|next| next.at_ms.get()), Some(ends));
}
