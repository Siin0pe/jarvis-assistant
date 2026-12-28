//! What Jarvis says of the reminders, against dates known by hand and
//! against the calendar for every day of two years.

use jiff::ToSpan;
use jiff::civil::date;
use jiff::tz::TimeZone;

use super::{Lang, Period, Reminder, Ring, Words, list, next_ms, noted};
use crate::model::{DayName, Repeat};

const ZONE: &str = "Europe/Paris";

fn ms(at: jiff::civil::DateTime) -> u64 {
    let zone = TimeZone::get(ZONE).expect("a zone");
    let instant = at.to_zoned_datetime(zone).expect("a moment").timestamp();
    instant.as_millisecond().try_into().expect("after 1970")
}

fn reminder(text: &str, at: &str, repeat: Repeat, days: Vec<DayName>) -> Reminder {
    Reminder {
        id: "rem-1".to_owned(),
        text: text.to_owned(),
        at: at.to_owned(),
        time_zone: ZONE.to_owned(),
        repeat,
        days,
        created_at_ms: 0,
        last_rung_ms: None,
        snoozed_until_ms: None,
    }
}

fn once(at: &str) -> Reminder {
    reminder("le garage", at, Repeat::Once, Vec::new())
}

/// The French and the English of `reminders` on 28 December 2026 at noon.
fn said(reminders: &[&Reminder]) -> [String; 2] {
    let now = ms(date(2026, 12, 28).at(12, 0, 0, 0));
    let rings: Vec<Ring<'_>> = reminders
        .iter()
        .map(|reminder| Ring {
            reminder,
            at_ms: next_ms(reminder).expect("a date"),
        })
        .collect();
    let said = list(&rings, None, 0, now).expect("written");
    [said.get(Lang::Fr).to_owned(), said.get(Lang::En).to_owned()]
}

#[test]
fn the_hour_alone_is_today_and_another_day_is_dated() {
    for (at, fr, en) in [
        ("2026-12-28T23:14:00", "23:14", "11:14 PM"),
        (
            "2026-12-29T00:05:00",
            "mardi 29 décembre à 00:05",
            "Tuesday, December 29 at 12:05 AM",
        ),
        (
            "2026-12-30T09:00:00",
            "mercredi 30 décembre à 09:00",
            "Wednesday, December 30 at 9:00 AM",
        ),
        (
            "2027-01-02T09:00:00",
            "samedi 2 janvier 2027 à 09:00",
            "Saturday, January 2, 2027 at 9:00 AM",
        ),
    ] {
        let [french, english] = said(&[&once(at)]);
        assert_eq!(french, format!("le garage, {fr}."));
        // CLDR puts a narrow space before « PM ».
        let english = english.replace('\u{202f}', " ");
        assert_eq!(english, format!("le garage, {en}."));
    }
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

#[test]
fn a_repeat_says_its_days() {
    for (repeat, days, fr, en) in [
        (Repeat::Daily, vec![], "chaque jour", "every day"),
        (
            Repeat::Weekdays,
            vec![],
            "chaque lundi, mardi, mercredi, jeudi et vendredi",
            "every Monday, Tuesday, Wednesday, Thursday, and Friday",
        ),
        (Repeat::Weekly, vec![], "chaque mardi", "every Tuesday"),
        (
            Repeat::Weekly,
            vec![DayName::Monday, DayName::Thursday],
            "chaque lundi et jeudi",
            "every Monday and Thursday",
        ),
        (Repeat::Monthly, vec![], "chaque mois", "every month"),
        (Repeat::Yearly, vec![], "chaque année", "every year"),
    ] {
        let [french, english] = said(&[&reminder("x", "2026-12-29T09:00:00", repeat, days)]);
        assert!(french.ends_with(&format!(" ({fr}).")), "{french}");
        assert!(english.ends_with(&format!(" ({en}).")), "{english}");
    }
}

#[test]
fn a_postponed_a_rung_and_no_reminder_are_told() {
    let mut postponed = once("2026-12-28T11:50:00");
    postponed.snoozed_until_ms = Some(ms(date(2026, 12, 28).at(12, 10, 0, 0)));
    let mut rung = once("2026-12-28T11:00:00");
    rung.last_rung_ms = Some(ms(date(2026, 12, 28).at(11, 0, 0, 0)));
    let [french, _] = said(&[&postponed, &rung]);
    assert_eq!(french, "le garage, 12:10.\nle garage, déjà sonné.");
    let none = ["Aucun rappel.", "No reminder."];
    assert_eq!(said(&[]), none);
}

#[test]
fn a_change_is_noted_and_the_days_with_no_reminder_are_said() {
    let now = ms(date(2026, 12, 28).at(12, 0, 0, 0));
    let noted = noted(&once("2026-12-30T09:00:00"), &[], now).expect("written");
    assert_eq!(
        noted.get(Lang::Fr),
        "C'est noté : le garage, mercredi 30 décembre à 09:00."
    );
    let first = date(2027, 1, 1);
    for (last, fr) in [
        (first, "Aucun rappel, vendredi 1 janvier 2027."),
        (
            date(2027, 1, 3),
            "Aucun rappel, vendredi 1 janvier 2027 – dimanche 3 janvier 2027.",
        ),
    ] {
        let none = list(&[], Some(Period { first, last }), 0, now).expect("written");
        assert_eq!(none.get(Lang::Fr), fr);
    }
}

#[test]
fn the_reminders_of_other_days_and_those_beside_a_new_one_are_told() {
    let now = ms(date(2026, 12, 28).at(12, 0, 0, 0));
    let day = date(2026, 12, 29);
    let days = Period {
        first: day,
        last: day,
    };
    let none = list(&[], Some(days), 3, now).expect("written");
    assert_eq!(
        none.get(Lang::Fr),
        "Aucun rappel, mardi 29 décembre 2026.\nAutres jours : 3."
    );
    let running = reminder("Minuteur", "2026-12-28T12:20:00", Repeat::Once, Vec::new());
    let new = reminder("Minuteur", "2026-12-28T12:10:00", Repeat::Once, Vec::new());
    let other = Ring {
        reminder: &running,
        at_ms: next_ms(&running).expect("a date"),
    };
    let noted = noted(&new, &[other], now).expect("written");
    assert_eq!(
        noted.get(Lang::Fr),
        "C'est noté : Minuteur, 12:10.\nIl y a aussi : Minuteur, 12:20."
    );
}
