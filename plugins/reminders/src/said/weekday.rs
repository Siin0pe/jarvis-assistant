//! The weekday the user named for a one-time reminder: the model works a
//! date out wrong now and then (« vendredi » given as a Saturday).

use jiff::civil::{Date, DateTime, Time, Weekday};

use super::words::{normalize, split};

/// The weekdays, in French and English.
const WEEKDAYS: &[(&str, Weekday)] = &[
    ("lundi", Weekday::Monday),
    ("mardi", Weekday::Tuesday),
    ("mercredi", Weekday::Wednesday),
    ("jeudi", Weekday::Thursday),
    ("vendredi", Weekday::Friday),
    ("samedi", Weekday::Saturday),
    ("dimanche", Weekday::Sunday),
    ("monday", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("saturday", Weekday::Saturday),
    ("sunday", Weekday::Sunday),
];

/// Words that may come before a weekday and leave it the day meant. Any
/// other (« avant vendredi », « la veille de vendredi ») may mean another
/// day: nothing is checked.
const LEADS: &[&str] = &["ce", "le", "pour", "on", "this", "next", "for"];

/// Before this hour, « vendredi à minuit » may be the night that ends
/// Friday: nothing is checked.
const NIGHT_ENDS: i8 = 5;

/// The weekday `said` names, `None` with no weekday, several, or one that
/// may not be the day meant.
fn named(said: &str) -> Option<Weekday> {
    let text = normalize(said);
    let mut before = None;
    let mut found = None;
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        if let Some((_, day)) = WEEKDAYS.iter().find(|(name, _)| *name == word) {
            if found.is_some() || before.is_some_and(|lead| !LEADS.contains(&lead)) {
                return None;
            }
            found = Some(*day);
        }
        before = Some(word);
    }
    found
}

/// The weekday named in one of `said` when `at` falls on another one.
pub(super) fn contradicted<'a>(
    said: impl IntoIterator<Item = &'a str>,
    at: DateTime,
) -> Option<Weekday> {
    if at.hour() < NIGHT_ENDS {
        return None;
    }
    let day = said.into_iter().find_map(named)?;
    (day != at.weekday()).then_some(day)
}

/// The weekday `said` names and nothing else: « jeudi », « ce jeudi ». « Jeudi
/// 31 décembre » and « jeudi en huit » say more.
pub(crate) fn alone(said: &str) -> Option<Weekday> {
    let text = normalize(said);
    let only = split(&text)
        .into_iter()
        .all(|word| LEADS.contains(&word) || WEEKDAYS.iter().any(|(name, _)| *name == word));
    only.then(|| named(said)).flatten()
}

/// The next `day` at `time` after `now`: today when that hour is still ahead.
/// The model counted it wrong twice in a row, so the refusal gives it.
pub(super) fn next(day: Weekday, time: Time, now: DateTime) -> Date {
    if now.weekday() == day && time > now.time() {
        return now.date();
    }
    // Only past the year 9999.
    now.date().nth_weekday(1, day).unwrap_or(now.date())
}

#[cfg(test)]
mod tests {
    use jiff::civil::{DateTime, Weekday, date};

    use super::{alone, contradicted, next};

    #[test]
    fn a_weekday_alone_says_nothing_else() {
        assert_eq!(alone("ce Jeudi"), Some(Weekday::Thursday));
        assert_eq!(alone("friday"), Some(Weekday::Friday));
        for more in [
            "jeudi 31 décembre",
            "jeudi en huit",
            "jeudi prochain",
            "avant jeudi",
            "jeudi ou vendredi",
            "demain",
            "",
        ] {
            assert_eq!(alone(more), None, "{more}");
        }
    }

    #[test]
    fn the_next_weekday_is_today_only_while_its_hour_is_ahead() {
        // A Sunday.
        let now = date(2026, 12, 27).at(12, 0, 0, 0);
        for (day, hour, expected) in [
            (Weekday::Friday, 9, date(2027, 1, 1)),
            (Weekday::Monday, 9, date(2026, 12, 28)),
            (Weekday::Sunday, 13, date(2026, 12, 27)),
            (Weekday::Sunday, 12, date(2027, 1, 3)),
        ] {
            let time = jiff::civil::time(hour, 0, 0, 0);
            assert_eq!(next(day, time, now), expected, "{day:?} {hour}");
        }
    }

    /// Saturday 26 December 2026, at nine.
    fn saturday() -> DateTime {
        date(2026, 12, 26).at(9, 0, 0, 0)
    }

    #[test]
    fn a_date_on_another_weekday_than_the_one_said_is_found() {
        for said in [
            "vendredi",
            "Vendredi prochain à 9 h",
            "ce vendredi",
            "vendredi 25 décembre",
            "vendredi après-midi",
            "on Friday at 9",
            "next friday",
        ] {
            assert_eq!(
                contradicted([said], saturday()),
                Some(Weekday::Friday),
                "{said}"
            );
        }
        assert_eq!(
            contradicted(["", "vendredi à 9 h"], saturday()),
            Some(Weekday::Friday),
            "the day may be in the time's words"
        );
    }

    #[test]
    fn a_right_or_doubtful_day_passes() {
        for said in [
            "",
            "samedi",
            "demain",
            "dans trois jours",
            "avant vendredi",
            "la veille de vendredi",
            "deux jours après vendredi",
            "vendredi ou samedi",
        ] {
            assert_eq!(contradicted([said], saturday()), None, "{said}");
        }
        let night = date(2026, 12, 26).at(0, 0, 0, 0);
        assert_eq!(contradicted(["vendredi à minuit"], night), None);
    }
}
