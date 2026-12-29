//! An hour given with no day (« à quinze heures »): the reminder is for the
//! next time it comes, never a later day the model chose (JAR-526).

use super::words::MERIDIEMS;
use super::{en, fr};
use crate::heard::heard;
use crate::said_length::{self, SaidLength};
use jiff::ToSpan as _;
use jiff::civil::DateTime;

heard! {
    /// Words that make an hour a delay, or count from something else (« une heure
    /// avant mon rendez-vous », « 30 hours from now »).
    COUNTED: &'static str;

    /// Days the plugin's day words leave out.
    FEASTS: &'static str;

    /// Words that announce an hour of the clock.
    HOUR_ANNOUNCERS: &'static str;

    /// The hours said as words after one of [`HOUR_ANNOUNCERS`], « vingt et une » included.
    pub(super) CLOCK_NUMBERS: &'static str;
}

heard! {
    /// Parts of a day whose name holds a word of [`COUNTED`].
    PARTS_NAMED_AFTER: &'static str;
    /// A word that makes what follows a date, but before these.
    DATE_LEADS: (&'static str, &'static [&'static str]);
    /// Hours of the clock with a name of their own.
    NAMED_HOURS: &'static str;
    /// What follows the number of an hour of the clock.
    HOUR_SIGNS: &'static str;
    /// How a day of the month ends: « 1er », « 15th ».
    pub(super) ORDINAL_ENDINGS: &'static str;
}

/// Whether `text`, normalized, surely gives an hour of the clock and no date:
/// « à quinze heures », « 15h30 », « midi ». A bare « 30 heures » may be a
/// timer. When in doubt, no: a right date is never refused.
pub(super) fn is_clock_hour(text: &str) -> bool {
    // « de l'après-midi » is a part of the day, not « après ».
    let text = PARTS_NAMED_AFTER
        .iter()
        .fold(text.to_owned(), |text, part| text.replace(part, ""));
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let dated = text.contains('/')
        || words
            .iter()
            .any(|word| COUNTED.contains(word) || FEASTS.contains(word) || is_ordinal(word))
        || words.windows(2).any(|pair| {
            DATE_LEADS
                .iter()
                .any(|(lead, but)| pair[0] == *lead && !but.contains(&pair[1]))
        });
    !dated
        && !is_a_length(&text)
        && (words.iter().any(|word| NAMED_HOURS.contains(word))
            || words.iter().any(|word| is_hour_mark(word))
            || words.windows(2).any(|pair| {
                is_hour(pair[0]) && HOUR_SIGNS.contains(&pair[1])
                    || HOUR_ANNOUNCERS.contains(&pair[0])
                        && (is_hour(pair[1]) || CLOCK_NUMBERS.contains(&pair[1]))
            }))
}

/// Whether `text` gives a length and no hour: « pour une dizaine de minutes »,
/// « 5 à 10 minutes », « à 2 petites minutes ».
fn is_a_length(text: &str) -> bool {
    matches!(said_length::read(text, false), Some(SaidLength::Of(_)))
        || said_length::is_unread(text, false, false)
}

/// Whether `word` is a day of the month: « 1er », « 15th ».
fn is_ordinal(word: &str) -> bool {
    let digits = word.trim_end_matches(|c: char| !c.is_ascii_digit());
    !digits.is_empty() && ORDINAL_ENDINGS.contains(&&word[digits.len()..])
}

/// Whether `word` is an hour with its mark: « 15h », « 15h30 », « 9am ».
fn is_hour_mark(word: &str) -> bool {
    word.split_once('h')
        .or_else(|| MERIDIEMS.iter().find_map(|mark| word.split_once(*mark)))
        .is_some_and(|(hour, rest)| is_hour(hour) && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `word` is a number of the clock: a delay under a day ends at the
/// next time its hour comes, so it may be taken for one.
fn is_hour(word: &str) -> bool {
    word.parse::<u8>().is_ok_and(|hour| hour < 24)
}

/// When the hour of `at` next comes, seen from `now`.
pub(super) fn next(at: DateTime, now: DateTime) -> DateTime {
    let today = now.date().to_datetime(at.time());
    // The present minute is not past, as `Store::create` reads it.
    let is_ahead = today.checked_add(1.minute()).is_ok_and(|end| end > now);
    if is_ahead {
        return today;
    }
    // Only past the year 9999.
    today.checked_add(1.day()).unwrap_or(today)
}

/// [`next`], when `at` is on another date.
pub(super) fn contradicted(at: DateTime, now: DateTime) -> Option<DateTime> {
    let next = next(at, now);
    (at.date() != next.date()).then_some(next)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{DateTime, date};

    use super::{contradicted, is_clock_hour};

    fn at(day: i8, hour: i8, minute: i8) -> DateTime {
        date(2026, 12, day).at(hour, minute, 0, 0)
    }

    /// Thursday 24 December 2026, 13:07.
    fn now() -> DateTime {
        at(24, 13, 7)
    }

    #[test]
    fn an_hour_still_ahead_is_todays() {
        let today = Some(at(24, 15, 0));
        assert_eq!(contradicted(at(25, 15, 0), now()), today);
        assert_eq!(contradicted(at(24, 15, 0), now()), None);
    }

    #[test]
    fn an_hour_already_past_is_tomorrows() {
        let tomorrow = Some(at(25, 12, 0));
        assert_eq!(contradicted(at(24, 12, 0), now()), tomorrow);
        assert_eq!(contradicted(at(26, 12, 0), now()), tomorrow);
        assert_eq!(contradicted(at(25, 12, 0), now()), None);
    }

    #[test]
    fn the_present_minute_is_still_today() {
        let now = date(2026, 12, 24).at(13, 7, 40, 0);
        assert_eq!(contradicted(at(24, 13, 7), now), None);
    }

    #[test]
    fn an_hour_of_the_clock_is_told_from_a_delay_and_a_date() {
        for said in [
            "à quinze heures",
            "à 15 heures",
            "15h",
            "à 15h30",
            "15 h",
            "vers huit heures",
            "à midi",
            "minuit",
            "à trois heures de l'après-midi",
            "à 9 heures le matin",
            "at 3 in the afternoon",
            "3 pm",
            "9am",
            "at 15:00",
        ] {
            assert!(is_clock_hour(said), "{said}");
        }
        for said in [
            "30 heures",
            "de 24 heures",
            "48h",
            "dix minutes",
            "pour une dizaine de minutes",
            "pour une petite heure",
            "5 à 10 minutes",
            "dans 30 heures",
            "30 hours from now",
            "in 30 hours",
            "une heure avant",
            "one hour before",
            "à noël à 18 h",
            "le 15 à 18 h",
            "le quinze à 18 h",
            "le 1er à 9 h",
            "le 15/01 à 18h",
            "on the 15th at 6 pm",
        ] {
            assert!(!is_clock_hour(said), "{said}");
        }
    }
}
