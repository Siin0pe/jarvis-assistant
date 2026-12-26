//! When a length ends, and when it is an hour of the clock.

use std::time::Duration;

use super::{colon_time_is_not, is_the_clock_of};

fn at(hour: i8, minute: i8) -> jiff::civil::DateTime {
    jiff::civil::date(2026, 12, 24).at(hour, minute, 0, 0)
}

#[test]
fn an_hour_is_of_the_clock_when_the_date_is_at_that_hour_today() {
    let hours = |hours: u64| Duration::from_secs(hours * 3_600);
    let now = at(16, 12);
    assert!(is_the_clock_of(hours(18), true, at(18, 0), now));
    assert!(is_the_clock_of(hours(6), true, at(18, 0), now));
    assert!(!is_the_clock_of(hours(6), true, at(18, 30), now));
    assert!(!is_the_clock_of(hours(30), true, at(6, 0), now));
    assert!(is_the_clock_of(hours(18), false, at(18, 0), now));
    assert!(!is_the_clock_of(hours(6), false, at(18, 0), now));
    let tomorrow = at(2, 0).tomorrow().unwrap();
    assert!(!is_the_clock_of(hours(2), true, tomorrow, now));
}

#[test]
fn a_time_with_a_colon_is_compared_with_the_date() {
    assert!(colon_time_is_not("1:30", Some(at(17, 42))));
    assert!(!colon_time_is_not("jusqu'à 18:30", Some(at(18, 30))));
    assert!(!colon_time_is_not("6:30", Some(at(18, 30))));
    assert!(!colon_time_is_not("dix minutes", Some(at(18, 30))));
}

#[test]
fn a_length_ends_that_long_after_now_to_the_second() {
    // 24 December 2026, 16:12:27.4 in Paris.
    let now = jiff::civil::date(2026, 12, 24)
        .at(16, 12, 27, 400_000_000)
        .in_tz("Europe/Paris")
        .unwrap();
    let at = super::after(&now, Duration::from_mins(10)).unwrap();
    assert_eq!(at.datetime().to_string(), "2026-12-24T16:22:27");
}
