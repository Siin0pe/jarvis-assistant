//! Calendars read over a window and the event the plugin writes.

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::{Source, calendar_of, occurrences};
use crate::event::{Attendee, CalendarName, NewEvent};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn paris() -> TimeZone {
    TimeZone::get("Europe/Paris").unwrap()
}

fn read(text: &str, from: &str, until: &str) -> Vec<crate::event::Event> {
    let source = Source {
        text,
        name: "test.ics",
        calendar: CalendarName::Local,
    };
    occurrences(&source, at(from), at(until), &paris()).unwrap()
}

const WEEKLY: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//T//EN\r\n\
BEGIN:VEVENT\r\nUID:standup@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
DTSTART;TZID=Europe/Paris:20261019T090000\r\nDTEND;TZID=Europe/Paris:20261019T091500\r\n\
RRULE:FREQ=WEEKLY;COUNT=3\r\nSUMMARY:Point d'équipe\r\nLOCATION:Salle 2\r\n\
BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:x\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n\
END:VEVENT\r\nEND:VCALENDAR\r\n";

#[test]
fn a_weekly_event_keeps_its_local_hour_across_the_change_of_time() {
    let events = read(WEEKLY, "2026-10-01T00:00:00Z", "2026-11-30T00:00:00Z");
    let starts: Vec<Timestamp> = events.iter().map(|event| event.start).collect();
    // Paris leaves summer time on 2026-10-25: 09:00 local is 07:00 UTC,
    // then 08:00 UTC.
    assert_eq!(
        starts,
        [
            at("2026-10-19T07:00:00Z"),
            at("2026-10-26T08:00:00Z"),
            at("2026-11-02T08:00:00Z"),
        ]
    );
    let first = &events[0];
    assert_eq!(first.title, "Point d'équipe");
    assert_eq!(first.location.as_deref(), Some("Salle 2"));
    assert_eq!(first.uid, "standup@example.com");
    assert_eq!(
        first.end.duration_since(first.start),
        SignedDuration::from_mins(15)
    );
    assert_eq!(first.alarm, Some(SignedDuration::from_mins(10)));
}

#[test]
fn only_the_occurrences_inside_the_window_are_read() {
    let events = read(WEEKLY, "2026-10-26T00:00:00Z", "2026-10-27T00:00:00Z");
    assert_eq!(events.len(), 1);
}

#[test]
fn a_whole_day_and_a_floating_time_are_read_on_the_users_zone() {
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//T//EN\r\n\
BEGIN:VEVENT\r\nUID:a\r\nDTSTAMP:20260101T000000Z\r\nDTSTART;VALUE=DATE:20261210\r\nDTEND;VALUE=DATE:20261211\r\nSUMMARY:Congé\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b\r\nDTSTAMP:20260101T000000Z\r\nDTSTART:20261210T140000\r\nDTEND:20261210T150000\r\nSUMMARY:Dentiste\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";
    let events = read(text, "2026-12-09T00:00:00Z", "2026-12-12T00:00:00Z");
    assert_eq!(events.len(), 2);
    let day = events.iter().find(|event| event.uid == "a").unwrap();
    assert!(day.all_day);
    assert_eq!(day.start, at("2026-12-09T23:00:00Z"));
    let dentist = events.iter().find(|event| event.uid == "b").unwrap();
    assert!(!dentist.all_day);
    assert_eq!(dentist.start, at("2026-12-10T13:00:00Z"));
}

#[test]
fn text_that_is_not_icalendar_is_refused_without_its_content() {
    let source = Source {
        text: "secret meeting notes",
        name: "notes.ics",
        calendar: CalendarName::Local,
    };
    let error = occurrences(
        &source,
        at("2026-01-01T00:00:00Z"),
        at("2027-01-01T00:00:00Z"),
        &paris(),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("notes.ics"), "{error}");
    assert!(!error.contains("secret"), "{error}");
}

#[test]
fn a_written_event_reads_back_with_its_people_and_its_escaped_text() {
    let new = NewEvent::new(
        "Revue; budget, Q1",
        at("2026-12-10T09:00:00Z"),
        at("2026-12-10T10:00:00Z"),
        Some("Salle 2".to_owned()),
        Some("Ligne 1\nLigne 2".to_owned()),
        vec![Attendee::parse("paul@example.com").unwrap()],
    )
    .unwrap();
    let me = Attendee::parse("me@example.com").unwrap();
    let text = calendar_of(&new, "uid-1@jarvis", Some(&me), at("2026-12-01T00:00:00Z")).unwrap();
    // RFC 5545 3.1 folds a line past 75 octets: read it unfolded.
    let unfolded = text.replace("\r\n ", "");
    assert!(
        unfolded.contains("ORGANIZER:mailto:me@example.com"),
        "{text}"
    );
    assert!(unfolded.contains("mailto:paul@example.com"), "{text}");
    assert!(unfolded.contains("RSVP=TRUE"), "{text}");
    assert!(unfolded.contains(r"SUMMARY:Revue\; budget\, Q1"), "{text}");

    let events = read(&text, "2026-12-10T00:00:00Z", "2026-12-11T00:00:00Z");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Revue; budget, Q1");
    assert_eq!(events[0].start, at("2026-12-10T09:00:00Z"));
}

#[test]
fn an_invitation_without_the_users_address_is_refused() {
    let new = NewEvent::new(
        "Revue",
        at("2026-12-10T09:00:00Z"),
        at("2026-12-10T10:00:00Z"),
        None,
        None,
        vec![Attendee::parse("paul@example.com").unwrap()],
    )
    .unwrap();
    assert!(calendar_of(&new, "u", None, at("2026-12-01T00:00:00Z")).is_err());
}
