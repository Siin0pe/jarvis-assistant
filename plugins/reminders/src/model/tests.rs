//! The reminder rules: repeats, local time across a daylight-saving change,
//! the last day of a shorter month, and a one-time reminder's end.

use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::{DayName, MAX_TEXT_CHARS, Reminder, RemindersError, Repeat, parse_at};

/// A reminder in `Europe/Paris`, unless `zone` says otherwise.
fn reminder(at: &str, repeat: Repeat, days: &[DayName]) -> Reminder {
    reminder_in(at, repeat, days, "Europe/Paris")
}

/// A reminder in `zone`.
fn reminder_in(at: &str, repeat: Repeat, days: &[DayName], zone: &str) -> Reminder {
    Reminder {
        id: "rem-1".into(),
        text: "appeler Paul".into(),
        at: at.into(),
        time_zone: zone.into(),
        repeat,
        days: days.to_vec(),
        created_at_ms: 0,
        last_rung_ms: None,
        snoozed_until_ms: None,
    }
}

/// `ms` in `zone`, as `YYYY-MM-DD HH:MM (UTC±HH:MM)`.
fn local(ms: u64, zone: &str) -> String {
    let stamp = i64::try_from(ms).expect("in range");
    let stamp = Timestamp::from_millisecond(stamp).expect("a timestamp");
    stamp
        .to_zoned_datetime(TimeZone::get(zone).expect("a zone"))
        .strftime("%Y-%m-%d %H:%M (UTC%:z)")
        .to_string()
}

#[test]
fn a_daily_reminder_keeps_its_local_hour_across_the_spring_change() {
    let daily = reminder("2026-03-28T09:00:00", Repeat::Daily, &[]);
    let first = daily.first_ms().expect("the first occurrence");
    let next = daily
        .next_after(Some(first))
        .expect("a next occurrence")
        .expect("a daily reminder always comes back");
    assert_eq!(local(first, "Europe/Paris"), "2026-03-28 09:00 (UTC+01:00)");
    assert_eq!(next - first, 23 * 3_600_000);
    assert_eq!(local(next, "Europe/Paris"), "2026-03-29 09:00 (UTC+02:00)");
}

#[test]
fn a_daily_reminder_keeps_its_local_hour_across_the_autumn_change() {
    let daily = reminder("2026-10-24T09:00:00", Repeat::Daily, &[]);
    let first = daily.first_ms().expect("the first occurrence");
    let next = daily
        .next_after(Some(first))
        .expect("a next occurrence")
        .expect("a daily reminder always comes back");
    assert_eq!(next - first, 25 * 3_600_000);
    assert_eq!(local(next, "Europe/Paris"), "2026-10-25 09:00 (UTC+01:00)");
}

#[test]
fn a_local_hour_the_zone_skips_moves_forward() {
    let daily = reminder("2026-03-29T02:30:00", Repeat::Daily, &[]);
    let first = daily.first_ms().expect("the first occurrence");
    assert_eq!(local(first, "Europe/Paris"), "2026-03-29 03:30 (UTC+02:00)");
}

#[test]
fn weekdays_skip_the_weekend() {
    // Friday 11 December 2026, 08:00.
    let weekday = reminder("2026-12-11T08:00:00", Repeat::Weekdays, &[]);
    let first = weekday.first_ms().expect("the first occurrence");
    let next = weekday
        .next_after(Some(first))
        .expect("a next occurrence")
        .expect("a weekday reminder always comes back");
    assert_eq!(local(next, "Europe/Paris"), "2026-12-14 08:00 (UTC+01:00)");
}

#[test]
fn chosen_weekdays_come_back_in_their_order() {
    // Wednesday 9 December 2026.
    let weekly = reminder(
        "2026-12-09T09:00:00",
        Repeat::Weekly,
        &[DayName::Monday, DayName::Friday],
    );
    let first = weekly.first_ms().expect("the first occurrence");
    let friday = weekly
        .next_after(Some(first))
        .expect("a next occurrence")
        .expect("a weekly reminder always comes back");
    assert_eq!(
        local(friday, "Europe/Paris"),
        "2026-12-11 09:00 (UTC+01:00)"
    );
    let monday = weekly
        .next_after(Some(friday))
        .expect("a next occurrence")
        .expect("a weekly reminder always comes back");
    assert_eq!(
        local(monday, "Europe/Paris"),
        "2026-12-14 09:00 (UTC+01:00)"
    );
}

#[test]
fn a_monthly_reminder_takes_the_last_day_of_a_shorter_month() {
    let monthly = reminder("2026-01-31T09:00:00", Repeat::Monthly, &[]);
    let first = monthly.first_ms().expect("the first occurrence");
    let february = monthly
        .next_after(Some(first))
        .expect("a next occurrence")
        .expect("a monthly reminder always comes back");
    assert_eq!(
        local(february, "Europe/Paris"),
        "2026-02-28 09:00 (UTC+01:00)"
    );
    let march = monthly
        .next_after(Some(february))
        .expect("a next occurrence")
        .expect("a monthly reminder always comes back");
    assert_eq!(local(march, "Europe/Paris"), "2026-03-31 09:00 (UTC+02:00)");
}

#[test]
fn a_yearly_reminder_of_february_29_falls_on_the_28th() {
    let yearly = reminder("2024-02-29T09:00:00", Repeat::Yearly, &[]);
    let first = yearly.first_ms().expect("the first occurrence");
    let next = yearly
        .next_after(Some(first))
        .expect("a next occurrence")
        .expect("a yearly reminder always comes back");
    assert_eq!(local(next, "Europe/Paris"), "2025-02-28 09:00 (UTC+01:00)");
}

#[test]
fn a_one_time_reminder_has_no_second_occurrence() {
    let once = reminder("2026-12-10T09:00:00", Repeat::Once, &[]);
    let first = once.first_ms().expect("the first occurrence");
    assert_eq!(once.next_after(None).expect("first"), Some(first));
    assert_eq!(once.next_after(Some(first)).expect("after"), None);
}

#[test]
fn a_date_can_be_written_the_ways_a_model_writes_it() {
    for text in [
        "2026-12-10T09:00:00",
        "2026-12-10T09:00",
        "2026-12-10 09:00",
        "2026-12-10",
        "2026-12-10T09:00:00+01:00",
    ] {
        assert!(parse_at(text).is_ok(), "{text}");
    }
    assert!(parse_at("demain").is_err());
}

#[test]
fn a_zone_is_needed_and_read_from_the_reminder() {
    let bad = reminder_in("2026-12-10T09:00:00", Repeat::Once, &[], "Mars/Olympus");
    assert!(bad.check().is_err());
    let empty = reminder_in("2026-12-10T09:00:00", Repeat::Once, &[], "Europe/Paris");
    let mut empty = empty;
    empty.text = "  ".into();
    assert!(matches!(empty.check(), Err(RemindersError::BadText { .. })));
    let long = "a".repeat(MAX_TEXT_CHARS + 1);
    let mut long_reminder = reminder("2026-12-10T09:00:00", Repeat::Once, &[]);
    long_reminder.text = long;
    assert!(matches!(
        long_reminder.check(),
        Err(RemindersError::BadText { .. })
    ));
}

#[test]
fn days_belong_to_a_weekly_repeat_only() {
    let daily = reminder("2026-12-10T09:00:00", Repeat::Daily, &[DayName::Monday]);
    assert!(daily.check().is_err());
    let weekly = reminder("2026-12-10T09:00:00", Repeat::Weekly, &[DayName::Monday]);
    assert!(weekly.check().is_ok());
}
