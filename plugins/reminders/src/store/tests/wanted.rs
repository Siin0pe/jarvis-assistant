//! Which reminders a listing is about.

use jiff::ToSpan as _;
use jiff::civil::date;

use super::{NewReminder, Repeat, Store, instant, model, new};
use crate::period::Period;

const NOW: &str = "2026-12-27T12:00:00";

fn store() -> Store {
    let mut store = Store::default();
    for (id, text, first, repeat) in [
        ("g", "le garage", "2026-12-31T11:00:00", Repeat::Once),
        ("m", "Minuteur", "2026-12-27T14:45:00", Repeat::Once),
        ("v", "les vitamines", "2026-12-28T08:00:00", Repeat::Daily),
    ] {
        let reminder = NewReminder {
            repeat,
            ..new(text, first)
        };
        let created = store.create(reminder, instant(NOW), id.into());
        created.expect("created");
    }
    store
}

/// The ids and the local moments listed.
fn wanted(text: Option<&str>, days: Option<(i8, i8)>) -> Vec<(String, String)> {
    let days = days.map(|(first, last)| {
        let period = Period {
            first: date(2026, 12, first),
            last: date(2026, 12, last),
        };
        period.bounds("Europe/Paris").expect("days")
    });
    let store = store();
    let rings = store.wanted(text, days).expect("listed");
    let told = rings.iter().map(|ring| {
        let at = model::local(ring.at_ms.expect("to come"), "Europe/Paris").expect("a date");
        let moment = at.strftime("%d %H:%M").to_string();
        (ring.reminder.id.clone(), moment)
    });
    told.collect()
}

fn all() -> Vec<(String, String)> {
    pairs(&[("m", "27 14:45"), ("v", "28 08:00"), ("g", "31 11:00")])
}

fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = all.iter().map(|(id, at)| ((*id).into(), (*at).into()));
    owned.collect()
}

#[test]
fn a_word_names_a_reminder_and_an_unknown_one_hides_none() {
    assert_eq!(wanted(Some("GARAGE"), None), pairs(&[("g", "31 11:00")]));
    assert_eq!(wanted(Some("timer"), None), all());
    assert_eq!(wanted(Some(" "), None), all());
}

#[test]
fn a_day_has_its_reminders_and_a_repeat_its_occurrence_of_that_day() {
    let thursday = pairs(&[("v", "31 08:00"), ("g", "31 11:00")]);
    assert_eq!(wanted(None, Some((31, 31))), thursday);
    assert_eq!(wanted(None, Some((27, 27))), pairs(&[("m", "27 14:45")]));
    assert_eq!(wanted(None, Some((27, 31))), all());
}

#[test]
fn a_reminder_named_is_told_even_on_another_day() {
    let garage = pairs(&[("g", "31 11:00")]);
    assert_eq!(wanted(Some("garage"), Some((27, 27))), garage);
}

#[test]
fn a_reminder_already_rung_is_of_no_day() {
    let mut store = store();
    store.reminders[1].last_rung_ms = Some(instant("2026-12-27T14:45:00"));
    let today = Period {
        first: date(2026, 12, 27),
        last: date(2026, 12, 27),
    };
    let bounds = today.bounds("Europe/Paris").expect("a day");
    assert!(store.wanted(None, Some(bounds)).expect("listed").is_empty());
    assert_eq!(store.wanted(None, None).expect("listed").len(), 3);
}

/// Whatever the days, right or wrong, every reminder is listed or counted.
#[test]
fn no_reminder_is_hidden_by_the_days_asked_about() {
    let store = store();
    let today = date(2026, 12, 27);
    for from in 0..12_i64 {
        for length in 0..5_i64 {
            let first = today.checked_add(from.days()).expect("a day");
            let last = first.checked_add(length.days()).expect("a day");
            let days = Period { first, last }.bounds("Europe/Paris").expect("days");
            let listed = store.wanted(None, Some(days)).expect("listed").len();
            let outside = store.outside(days).expect("counted");
            assert_eq!(listed + outside, store.reminders.len(), "{first} {last}");
        }
    }
}
