//! The day and the hour of a request that says both in one go: « rappelle-moi
//! le 3 janvier à midi d'appeler Paul ». The model left them out of its call
//! and wrote this year: 20 times in 30, no reminder was made (JAR-763).
//!
//! Only that shape is read, and nothing when the rest names another moment:
//! in « rappelle-moi à 18h que j'ai rendez-vous demain à 9h », the day is not
//! the reminder's.

use jiff::civil::Time;

use super::beside::LONGEST;
use super::day::names_another_time;
use super::named_day::{self, NamedDay};
use super::words::MERIDIEMS;
use super::{en, fr};
use crate::heard::heard;

/// The words of a reminder's day and hour.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InOneGo {
    /// « Le 3 janvier ».
    pub(crate) day: String,
    /// « À 12h00 ».
    pub(crate) hour: String,
    pub(crate) time: Time,
}

heard! {
    /// The words before the day, folded and typed in haste too.
    REMINDS: [&'static str; 2];
    /// Words that go on with the hour: « 9 heures et demie », « 9h moins le
    /// quart ».
    PARTS_OF_AN_HOUR: &'static str;
    /// Words before the hour.
    AT: &'static str;
    NOON: &'static str;
    /// What follows the number of an hour.
    HOURS: &'static str;
}

/// No day of the month: any number after the hour may be another moment.
const NO_DAY: i8 = -1;

/// The day and hour `text` says right after it asks for a reminder.
pub(crate) fn read(text: &str) -> Option<InOneGo> {
    let words = named_day::words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let asked = words
        .windows(2)
        .position(|pair| REMINDS.iter().any(|asks| pair == asks))?;
    let (day, after) = day(&words[asked + 2..])?;
    let (time, rest) = hour(after)?;
    if rest.iter().any(|word| PARTS_OF_AN_HOUR.contains(word)) {
        return None;
    }
    // « Rappelle-moi demain à 20h de réviser, euh non, ce soir ». « Une » is 1.
    let rest: Vec<&str> = rest.iter().copied().filter(|word| *word != "1").collect();
    (!names_another_time(&rest.join(" "), NO_DAY)).then(|| InOneGo {
        day: day.join(" "),
        hour: format!("à {}h{:02}", time.hour(), time.minute()),
        time,
    })
}

/// The longest day that begins `words`, and what follows. A weekday is left to
/// the model's date.
fn day<'a, 'b>(words: &'b [&'a str]) -> Option<(&'b [&'a str], &'b [&'a str])> {
    (1..=LONGEST.min(words.len()))
        .rev()
        .map(|length| words.split_at(length))
        .find(|(day, _)| {
            named_day::read(&day.join(" ")).is_some_and(|day| day != NamedDay::Weekday)
        })
}

/// The hour that begins `words`, and what follows: « à 9 h 30 », « a 10h »,
/// « midi », "at 9 am". Midnight may be either end of the day.
fn hour<'a, 'b>(words: &'b [&'a str]) -> Option<(Time, &'b [&'a str])> {
    let words = match words {
        [at, rest @ ..] if AT.contains(at) => rest,
        _ => words,
    };
    let (hour, minute, rest) = match words {
        [noon, rest @ ..] if NOON.contains(noon) => (12, 0, rest),
        [hour, half, rest @ ..] if MERIDIEMS.contains(half) => {
            (twelve(hour.parse().ok()?, half)?, 0, rest)
        }
        [hour, sign, minute, rest @ ..] if HOURS.contains(sign) && minute.parse::<i8>().is_ok() => {
            (hour.parse().ok()?, minute.parse().ok()?, rest)
        }
        [hour, sign, rest @ ..] if HOURS.contains(sign) => (hour.parse().ok()?, 0, rest),
        [word, rest @ ..] => {
            if let Some((hour, minute)) = word.split_once('h') {
                let minute = if minute.is_empty() { "0" } else { minute };
                (hour.parse().ok()?, minute.parse().ok()?, rest)
            } else {
                let (hour, half) = word.split_at_checked(word.len().checked_sub(2)?)?;
                (twelve(hour.parse().ok()?, half)?, 0, rest)
            }
        }
        [] => return None,
    };
    Some((Time::new(hour, minute, 0, 0).ok()?, rest))
}

/// The hour of the day for "9 am" or "9 pm".
fn twelve(hour: i8, half: &str) -> Option<i8> {
    let hour = (1..=12).contains(&hour).then_some(hour % 12)?;
    match half {
        "am" => Some(hour),
        "pm" => Some(hour + 12),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn a_day_and_an_hour_said_in_one_go_are_read() {
        for (text, day, hour) in [
            (
                "rappelle-moi le 3 janvier à midi d'appeler Paul",
                "le 3 janvier",
                "à 12h00",
            ),
            (
                "rappelle moi le 5 janvier a 10h la réunion",
                "le 5 janvier",
                "à 10h00",
            ),
            (
                "rappelle-moi le 2 février à 8 h de payer le loyer",
                "le 2 fevrier",
                "à 8h00",
            ),
            (
                "rappelle moi demain a 23h30 de sortir les poubelles stp",
                "demain",
                "à 23h30",
            ),
            (
                "rappelle-moi demain à 23 h 15 d'appeler le garage",
                "demain",
                "à 23h15",
            ),
            (
                "Tu peux me rappeler demain à 9h d'acheter une baguette ?",
                "demain",
                "à 9h00",
            ),
            (
                "rappelle-moi demain à neuf heures de sortir",
                "demain",
                "à 9h00",
            ),
            (
                "remind me tomorrow at 9 pm to call Paul",
                "tomorrow",
                "à 21h00",
            ),
        ] {
            let read = read(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((&*read.day, &*read.hour), (day, hour), "{text}");
        }
    }

    #[test]
    fn a_day_that_may_be_of_something_else_is_not_read() {
        for text in [
            "j'ai un examen demain, à 23h ce soir rappelle-moi de réviser",
            "j'ai un examen demain à 9h, rappelle-moi de réviser",
            "rappelle-moi demain à 23h de réviser, euh non, ce soir",
            "rappelle-moi demain à 23h de réviser, non, à 22h",
            "rappelle-moi ce soir à 23h de sortir le chien, demain à 23h les poubelles",
            "rappelle-moi à 23h que j'ai rendez-vous demain à 9h",
            "rappelle-moi à 23h demain j'ai un examen à 9h",
            "mon train est demain à 18h, rappelle-moi à 18h de faire ma valise",
            "rappelle-moi demain d'appeler Paul",
            "rappelle-moi jeudi à 9h",
            "rappelle-moi à 18h le 3 janvier c'est l'anniversaire de Paul",
            "rappelle-moi demain à 9 heures et demie",
            "rappelle-moi demain à 9h moins le quart",
            "rappelle-moi demain à 9h de réviser, non, lundi à 9:00",
            "rappelle-moi demain à minuit",
            "à 18h",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }
}
