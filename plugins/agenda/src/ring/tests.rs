//! Which event is said aloud, when, and in which words.

use std::collections::HashSet;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::{due, next_alarm, notice};
use crate::event::{CalendarName, Event};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn event(uid: &str, start: &str, alarm: Option<i64>) -> Event {
    let start = at(start);
    Event {
        uid: uid.to_owned(),
        title: "Réunion".to_owned(),
        start,
        end: start.checked_add(SignedDuration::from_hours(1)).unwrap(),
        all_day: false,
        location: None,
        alarm: alarm.map(SignedDuration::from_mins),
        calendar: CalendarName::Local,
    }
}

/// No event due.
const NONE: Vec<&Event> = Vec::new();

const LEAD: Option<SignedDuration> = Some(SignedDuration::from_mins(15));

#[test]
fn an_event_is_said_from_its_lead_until_it_starts_and_once() {
    let events = [event("a", "2026-12-10T10:00:00Z", None)];
    let said = HashSet::new();
    assert_eq!(due(&events, at("2026-12-10T09:44:00Z"), LEAD, &said), NONE);
    assert_eq!(
        due(&events, at("2026-12-10T09:45:00Z"), LEAD, &said).len(),
        1
    );
    assert_eq!(due(&events, at("2026-12-10T10:00:00Z"), LEAD, &said), NONE);

    let said = HashSet::from([("a".to_owned(), at("2026-12-10T10:00:00Z"))]);
    assert_eq!(due(&events, at("2026-12-10T09:50:00Z"), LEAD, &said), NONE);
}

#[test]
fn the_events_own_alarm_wins_over_the_settings_lead() {
    let events = [event("a", "2026-12-10T10:00:00Z", Some(5))];
    let said = HashSet::new();
    assert_eq!(due(&events, at("2026-12-10T09:50:00Z"), LEAD, &said), NONE);
    assert_eq!(
        due(&events, at("2026-12-10T09:55:00Z"), LEAD, &said).len(),
        1
    );
    assert_eq!(
        next_alarm(&events, at("2026-12-10T09:00:00Z"), LEAD),
        Some(at("2026-12-10T09:55:00Z"))
    );
}

#[test]
fn no_lead_and_no_alarm_says_nothing_and_a_whole_day_is_never_said() {
    let events = [event("a", "2026-12-10T10:00:00Z", None)];
    assert_eq!(
        due(&events, at("2026-12-10T09:59:00Z"), None, &HashSet::new()),
        NONE
    );
    assert_eq!(next_alarm(&events, at("2026-12-10T09:00:00Z"), None), None);

    let mut day = event("d", "2026-12-10T10:00:00Z", Some(30));
    day.all_day = true;
    assert_eq!(
        due(&[day], at("2026-12-10T09:45:00Z"), LEAD, &HashSet::new()),
        NONE
    );
}

#[test]
fn the_notice_is_spoken_in_each_language_with_its_hour_and_title() {
    let shown = notice(
        &event("a", "2026-12-10T10:00:00Z", None),
        at("2026-12-10T09:45:00Z"),
        &TimeZone::get("Europe/Paris").unwrap(),
    );
    assert!(shown.spoken);
    assert_eq!(shown.text.fr, "Dans 15 min, à 11:00 : Réunion.");
    assert_eq!(shown.text.en, "In 15 min, at 11:00: Réunion.");
    assert_eq!(shown.actions, Vec::new());
}
