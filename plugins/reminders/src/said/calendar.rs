//! The date of the day the user said, counted here: the model wrote the 1st
//! of January for « demain », said on 27 December, and this year for « le 3
//! janvier », which was refused as past.

use jiff::ToSpan as _;
use jiff::civil::{Date, DateTime};

use super::beside::{self, Beside};
use super::named_day::{self, NamedDay};
use super::span::Span;
use super::weekday::{self, NIGHT_ENDS};

/// Months looked through for a day some do not have, 29 February included.
const MONTHS_AHEAD: i32 = 8 * 12 + 1;

/// The moment of the day named in `day`, or in the words of the `time` when
/// `day` is empty, at the hour of `at`. `None` when no day is surely read, when
/// the two name different ones, or when it is a weekday, which `weekday` counts.
pub(super) fn counted(
    day: Option<&str>,
    time: Option<&str>,
    at: DateTime,
    now: DateTime,
) -> Option<DateTime> {
    let day = day.filter(|day| !day.trim().is_empty());
    let named = match (day, beside::read(time.unwrap_or_default())) {
        (Some(day), Beside::Hour) => named_day::read(day)?,
        (None, Beside::Day(named)) => named,
        (Some(day), Beside::Day(named)) if named_day::read(day) == Some(named) => named,
        _ => return None,
    };
    if is_of_another(named, at, now) {
        return None;
    }
    let date = date(named, at, now)?;
    if is_kept(named, date, at, now) {
        return Some(at);
    }
    let counted = date.to_datetime(at.time());
    // « Mardi 3 janvier » on a Sunday: one of the two is wrong.
    weekday::contradicted(day.into_iter().chain(time), counted)
        .is_none()
        .then_some(counted)
}

/// Whether the day of the month in `named` may be of something else, the model's
/// `at` being still to come on another day: « j'ai un vol le 3 janvier, rappelle-moi
/// le 2 ». Asked for the 3rd itself, the model errs on the year alone.
fn is_of_another(named: NamedDay, at: DateTime, now: DateTime) -> bool {
    let NamedDay::Date { day, month, .. } = named else {
        return false;
    };
    at > now && (at.day() != day || month.is_some_and(|month| at.month() != month))
}

/// Whether the model's `at` stands beside `date`: the night « demain soir, à
/// une heure du matin » ends in, or today for « demain ». That is the day begun
/// for « demain à neuf heures » said after midnight, or the reminder's own when
/// « demain » is of something else: « j'ai un examen demain, à 20 h ce soir ».
fn is_kept(named: NamedDay, date: Date, at: DateTime, now: DateTime) -> bool {
    let ends_it = at.hour() < NIGHT_ENDS && date.tomorrow().ok() == Some(at.date());
    let today = named == NamedDay::FromToday(1, Span::Days) && at.date() == now.date() && at > now;
    ends_it || today
}

/// The date of `named`, said at `now`, the model's `at` settling only what words
/// leave open.
fn date(named: NamedDay, at: DateTime, now: DateTime) -> Option<Date> {
    let today = now.date();
    let counted = match named {
        // A year with no month is not read.
        NamedDay::Weekday
        | NamedDay::Date {
            month: None,
            year: Some(_),
            ..
        } => return None,
        NamedDay::FromToday(count, span) => {
            let count = i64::from(count);
            // « Dans huit jours » and « dans quinze jours » are one and two
            // weeks, or the days they say.
            if span == Span::Days
                && [8, 15].contains(&count)
                && today.checked_add((count - 1).days()).ok() == Some(at.date())
            {
                return Some(at.date());
            }
            today.checked_add(match span {
                Span::Days => count.days(),
                Span::Weeks => count.weeks(),
                Span::Months => count.months(),
                Span::Years => count.years(),
            })
        }
        NamedDay::Date {
            day,
            month: Some(month),
            year: Some(year),
        } => Date::new(year, month, day),
        // The next time it comes. « Le 27 » is next month's once its hour has
        // passed; « le 27 décembre » is then over, a year being long to guess.
        NamedDay::Date {
            day,
            month,
            year: None,
        } => {
            // « Le 28 » does not say the month: the model may know it from what
            // was said before.
            if month.is_none() && at.day() == day && at > now {
                return Some(at.date());
            }
            return (0..MONTHS_AHEAD)
                .filter_map(|ahead| today.first_of_month().checked_add(ahead.months()).ok())
                .filter(|first| month.is_none_or(|month| first.month() == month))
                .filter_map(|first| Date::new(first.year(), first.month(), day).ok())
                .find(|date| {
                    *date > today || *date == today && (month.is_some() || at.time() > now.time())
                });
        }
    };
    counted.ok()
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, DateTime, date};

    use super::counted;

    /// The date counted for `day` at 9:00 on `today`, the model having written
    /// the 1st of January 2026.
    fn on(today: Date, day: &str) -> Option<Date> {
        let wrong = date(2026, 1, 1).at(9, 0, 0, 0);
        counted(Some(day), Some("à 9 h"), wrong, today.at(10, 0, 0, 0)).map(DateTime::date)
    }

    #[test]
    fn a_day_is_counted_over_the_end_of_a_month_and_of_the_year() {
        let sunday = date(2026, 12, 27);
        let eve = date(2026, 12, 31);
        let january = date(2027, 1, 30);
        for (today, said, expected) in [
            (sunday, "demain", date(2026, 12, 28)),
            (sunday, "après-demain", date(2026, 12, 29)),
            (sunday, "dans trois jours", date(2026, 12, 30)),
            (sunday, "dans une semaine", date(2027, 1, 3)),
            (sunday, "hier", date(2026, 12, 26)),
            (sunday, "le 3 janvier", date(2027, 1, 3)),
            (sunday, "le 2 février", date(2027, 2, 2)),
            (sunday, "le 20 décembre", date(2027, 12, 20)),
            (sunday, "le 27 décembre", sunday),
            (sunday, "le 31 décembre", eve),
            (sunday, "le 3", date(2027, 1, 3)),
            (sunday, "le 27", date(2027, 1, 27)),
            (sunday, "le 28", date(2026, 12, 28)),
            (sunday, "le 20 sept", date(2027, 9, 20)),
            (sunday, "le 29 février", date(2028, 2, 29)),
            (sunday, "le 3 janvier 2028", date(2028, 1, 3)),
            (sunday, "dimanche 3 janvier", date(2027, 1, 3)),
            (eve, "demain", date(2027, 1, 1)),
            (eve, "après-demain", date(2027, 1, 2)),
            (january, "dans trois jours", date(2027, 2, 2)),
            (january, "dans un mois", date(2027, 2, 28)),
            (january, "le 31", date(2027, 1, 31)),
            (date(2027, 2, 1), "le 31", date(2027, 3, 31)),
        ] {
            assert_eq!(on(today, said), Some(expected), "{said} on {today}");
        }
    }

    #[test]
    fn a_day_not_surely_read_is_left_to_the_other_checks() {
        for said in [
            "lundi",
            "mardi 3 janvier",
            "la veille de demain",
            "le 31 février",
            "vendredi 9",
            "",
        ] {
            assert_eq!(on(date(2026, 12, 27), said), None, "{said}");
        }
    }

    #[test]
    fn the_models_date_settles_what_words_leave_open() {
        let now = date(2026, 12, 27).at(10, 0, 0, 0);
        for (said, hour, day, expected) in [
            // Midnight: the night before tomorrow, or the one that ends it.
            ("demain", 0, 28, 28),
            ("demain", 0, 29, 29),
            ("demain", 0, 31, 28),
            ("demain", 9, 29, 28),
            ("demain soir", 1, 29, 29),
        ] {
            let at = date(2026, 12, day).at(hour, 0, 0, 0);
            let kept = counted(Some(said), None, at, now).map(|at| at.date().day());
            assert_eq!(kept, Some(expected), "{said} {at}");
        }
        for (said, wrote, expected) in [
            ("dans quinze jours", 10, 10),
            ("dans quinze jours", 11, 11),
            ("dans quinze jours", 20, 11),
            ("dans huit jours", 3, 3),
            ("dans dix jours", 5, 6),
        ] {
            let at = date(2027, 1, wrote).at(9, 0, 0, 0);
            let kept = counted(Some(said), None, at, now).map(|at| at.date().day());
            assert_eq!(kept, Some(expected), "{said} {at}");
        }
    }

    #[test]
    fn a_day_in_the_words_of_the_hour_counts_when_day_said_is_empty() {
        let now = date(2026, 12, 27).at(10, 0, 0, 0);
        let at = date(2026, 1, 3).at(12, 0, 0, 0);
        let expected = Some(date(2027, 1, 3).at(12, 0, 0, 0));
        assert_eq!(
            counted(Some(""), Some("le 3 janvier à midi"), at, now),
            expected
        );
        assert_eq!(counted(None, Some("à midi"), at, now), None);
    }

    #[test]
    fn tomorrow_said_after_midnight_may_be_the_day_begun() {
        let now = date(2026, 12, 27).at(0, 20, 0, 0);
        for (wrote, hour, expected) in [(27, 9, 27), (28, 9, 28), (30, 9, 28), (27, 0, 28)] {
            let at = date(2026, 12, wrote).at(hour, 0, 0, 0);
            let kept = counted(Some("demain"), None, at, now).map(|at| at.date().day());
            assert_eq!(kept, Some(expected), "{at}");
        }
    }

    /// « J'ai un examen demain, à 20h ce soir », « demain à 20h, euh non, ce
    /// soir »: whatever words the model copies, its right date holds.
    #[test]
    fn a_reminder_of_today_is_not_moved_to_tomorrow() {
        let now = date(2026, 12, 27).at(10, 0, 0, 0);
        let at = date(2026, 12, 27).at(20, 0, 0, 0);
        for day in ["", "demain", "ce soir", "aujourd'hui", "demain ce soir"] {
            for time in [
                "",
                "à 20h",
                "ce soir à 20h",
                "à 20h ce soir",
                "demain à 20h",
                "demain, à 20h ce soir",
                "demain à 20h, euh non, ce soir",
            ] {
                let kept = counted(Some(day), Some(time), at, now);
                assert!(kept.is_none_or(|kept| kept == at), "{day}, {time}");
            }
        }
        // An hour of today that has passed is no reminder's.
        let past = date(2026, 12, 27).at(9, 0, 0, 0);
        let moved = counted(Some("demain"), Some("à 9h"), past, now);
        assert_eq!(moved, Some(date(2026, 12, 28).at(9, 0, 0, 0)));
    }

    #[test]
    fn two_words_that_do_not_agree_count_nothing() {
        let now = date(2026, 12, 27).at(10, 0, 0, 0);
        let at = date(2027, 2, 3).at(9, 0, 0, 0);
        for (day, time) in [
            ("le 3", "à 9h le mois prochain"),
            ("demain", "lundi à 9h"),
            ("", "mardi 3 janvier à midi"),
            ("", "demain à 9h, lundi à 10h"),
            ("", "à 18h que j'ai rendez-vous demain à 9h"),
            ("le 3 janvier", "la veille à 18h"),
            ("le 3 janvier", "le lendemain à 9h"),
            ("le 3 janvier", "24 heures avant"),
            ("le 3 janvier", "24 heures après"),
            ("le 3 janvier", "à 9h en 2028"),
            ("demain", "ce soir à 20h"),
            ("demain", "après-demain à 9h"),
            ("", "January 3 twenty twenty eight at 9 a.m."),
        ] {
            assert_eq!(
                counted(Some(day), Some(time), at, now),
                None,
                "{day} {time}"
            );
        }
        // The model's month stands for a day said without one.
        assert_eq!(counted(Some("le 3"), Some("à 9h"), at, now), Some(at));
        let in_words = counted(
            None,
            Some("demain à trois heures et demie de l'après-midi"),
            at,
            now,
        );
        assert_eq!(in_words.map(DateTime::date), Some(date(2026, 12, 28)));
        for time in [
            "at 9 a.m.",
            "at 9 p.m.",
            "at 9 sharp",
            "at nine thirty",
            "at nine fifteen",
            "at nine forty",
            "at nine fifty",
            "à 18h pile",
            "à 18h précises",
        ] {
            let kept = counted(Some("demain"), Some(time), at, now);
            assert_eq!(kept.map(DateTime::date), Some(date(2026, 12, 28)), "{time}");
        }
        let both = counted(Some("demain"), Some("demain à 9h"), at, now);
        assert_eq!(both, Some(date(2026, 12, 28).at(9, 0, 0, 0)));
    }
}
