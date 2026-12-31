use jiff::civil::{Date, DateTime, Weekday, date};
use jiff::tz::TimeZone;
use jiff::{ToSpan as _, ZonedDateTime};

use std::time::Duration;

use super::{Moment, Shift, moment, shift};

/// The local date and time of `moment`.
fn local(moment: &Moment) -> DateTime {
    match moment {
        Moment::At(at) => *at,
        Moment::After(ends) => ends.datetime(),
    }
}

fn now(day: Date) -> ZonedDateTime {
    let zone = TimeZone::get("Europe/Paris").expect("a zone");
    day.at(13, 0, 0, 0).to_zoned_datetime(zone).expect("a time")
}

fn at(day: &str, time: &str, now: &ZonedDateTime) -> Option<DateTime> {
    let found = moment(day, time, now, None).expect("codes read");
    found.map(|moment| local(&moment))
}

const WEEKDAYS: [(&str, Weekday); 7] = [
    ("monday", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("saturday", Weekday::Saturday),
    ("sunday", Weekday::Sunday),
];

#[test]
fn each_code_is_the_calendars_for_every_day_of_two_years() {
    let mut today = date(2027, 1, 1);
    while today < date(2029, 1, 1) {
        let now = now(today);
        let ahead = |days: i64| today.checked_add(days.days()).expect("a day");
        for (code, days) in [("today", 0), ("tomorrow", 1), ("+2", 2), ("+3", 3)] {
            let expected = ahead(days).at(15, 0, 0, 0);
            assert_eq!(at(code, "15:00", &now), Some(expected), "{today} {code}");
        }
        for (code, weekday) in WEEKDAYS {
            for (hour, time) in [(15, "15:00"), (9, "09:00")] {
                let found = at(code, time, &now).expect("a date");
                assert_eq!(found.date().weekday(), weekday, "{today} {code}");
                assert_eq!(found.hour(), hour);
                let days = (found.date() - today).get_days();
                // Today's hour has passed at 9:00, not at 15:00.
                let range = if hour == 9 { 1..=7 } else { 0..=6 };
                assert!(range.contains(&days), "{today} {code} {time}: {found}");
            }
        }
        assert_eq!(at("", "15:00", &now), Some(today.at(15, 0, 0, 0)));
        assert_eq!(at("", "09:00", &now), Some(ahead(1).at(9, 0, 0, 0)));
        today = today.tomorrow().expect("a day");
    }
}

#[test]
fn a_duration_counts_from_now() {
    let now = now(date(2026, 12, 31));
    for (time, expected) in [
        ("PT10M", date(2026, 12, 31).at(13, 10, 0, 0)),
        ("PT11H30M", date(2027, 1, 1).at(0, 30, 0, 0)),
    ] {
        let found = moment("", time, &now, None).expect("read");
        assert!(matches!(found, Some(Moment::After(_))), "{time}");
        assert_eq!(at("today", time, &now), Some(expected), "{time}");
    }
}

#[test]
fn a_change_keeps_what_its_codes_leave_empty() {
    let now = now(date(2026, 12, 27));
    let kept = Some(date(2027, 1, 4).at(8, 30, 0, 0));
    let changed = |day, time| {
        let found = moment(day, time, &now, kept).expect("read");
        found.map(|moment| local(&moment))
    };
    assert_eq!(changed("", ""), None);
    assert_eq!(changed("", "10:00"), Some(date(2027, 1, 4).at(10, 0, 0, 0)));
    assert_eq!(
        changed("tomorrow", ""),
        Some(date(2026, 12, 28).at(8, 30, 0, 0))
    );
    // Its day has passed: the hour is the next time it comes.
    let rung = Some(date(2026, 12, 20).at(8, 30, 0, 0));
    let found = moment("", "15:00", &now, rung).expect("read");
    assert_eq!(
        found.map(|moment| local(&moment)),
        Some(date(2026, 12, 27).at(15, 0, 0, 0))
    );
}

#[test]
fn a_code_that_cannot_be_read_is_refused() {
    let now = now(date(2026, 12, 27));
    for (day, time) in [
        ("demain", "15:00"),
        ("tomorrow", ""),
        ("", "à 15 h"),
        ("", "P"),
        ("", "-PT5M"),
        ("", "PT0M"),
        ("tomorrow", "PT10M"),
    ] {
        assert!(moment(day, time, &now, None).is_err(), "{day} {time}");
    }
}

#[test]
fn a_signed_duration_adds_or_takes_off() {
    let five = Duration::from_secs(300);
    for (code, less) in [("+PT5M", false), ("-PT5M", true)] {
        let found = shift(code).expect("read");
        assert_eq!(found, Some(Shift { less, length: five }), "{code}");
    }
    for code in ["PT5M", "15:00", ""] {
        assert_eq!(shift(code).expect("read"), None, "{code}");
    }
    for code in ["+5", "-", "+PT0M", "+-PT5M"] {
        assert!(shift(code).is_err(), "{code}");
    }
}
