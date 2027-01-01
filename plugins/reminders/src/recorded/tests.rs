//! The date a receipt shows, against dates known by hand and against the
//! calendar for every day of two years.

use jiff::ToSpan;
use jiff::civil::date;
use jiff::tz::TimeZone;

use super::{Lang, Reminder, Words, date as recorded};
use crate::model::Repeat;

const ZONE: &str = "Europe/Paris";

fn ms(at: jiff::civil::DateTime) -> u64 {
    let zone = TimeZone::get(ZONE).expect("a zone");
    let instant = at.to_zoned_datetime(zone).expect("a moment").timestamp();
    instant.as_millisecond().try_into().expect("after 1970")
}

fn once(at: &str) -> Reminder {
    Reminder {
        id: "rem-1".to_owned(),
        text: "le garage".to_owned(),
        at: at.to_owned(),
        time_zone: ZONE.to_owned(),
        repeat: Repeat::Once,
        days: Vec::new(),
        created_at_ms: 0,
        last_rung_ms: None,
        snoozed_until_ms: None,
    }
}

#[test]
fn the_day_is_written_today_included_with_another_years_year() {
    let now = ms(date(2026, 12, 28).at(12, 0, 0, 0));
    for (at, fr, en) in [
        (
            "2026-12-28T23:14:00",
            "lundi 28 décembre à 23:14",
            "Monday, December 28 at 11:14 PM",
        ),
        (
            "2027-01-02T09:00:00",
            "samedi 2 janvier 2027 à 09:00",
            "Saturday, January 2, 2027 at 9:00 AM",
        ),
    ] {
        let said = recorded(&once(at), now).expect("written");
        assert_eq!(said.get(Lang::Fr), fr);
        // CLDR puts a narrow space before « PM ».
        assert_eq!(said.get(Lang::En).replace('\u{202f}', " "), en);
    }
}

#[test]
fn a_reminder_that_has_rung_records_no_date() {
    let mut rung = once("2026-12-28T11:00:00");
    rung.last_rung_ms = Some(ms(date(2026, 12, 28).at(11, 0, 0, 0)));
    assert_eq!(
        recorded(&rung, ms(date(2026, 12, 28).at(12, 0, 0, 0))),
        None
    );
}

#[test]
fn every_day_of_two_years_is_the_calendars() {
    let words = Words::new(Lang::Fr).expect("French");
    let zone = TimeZone::get(ZONE).expect("a zone");
    let at_noon = |day: jiff::civil::Date| {
        day.at(12, 0, 0, 0)
            .to_zoned_datetime(zone.clone())
            .expect("noon")
    };
    let first = date(2027, 1, 1);
    let names = [
        "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
    ];
    for ahead in 0..731 {
        let day = first.checked_add(ahead.days()).expect("a day");
        let said = words.moment(&at_noon(day), &at_noon(first));
        assert_eq!(said == "12:00", ahead == 0, "{day}: {said}");
        if ahead > 0 {
            let name = names[usize::try_from(day.weekday().to_monday_zero_offset()).unwrap()];
            assert!(
                said.contains(&format!("{name} {} ", day.day())),
                "{day}: {said}"
            );
            let year = day.year().to_string();
            assert_eq!(said.contains(&year), day.year() != 2027, "{day}: {said}");
        }
    }
}
