//! The day some words say, and nothing else: « après-demain », « le 3
//! janvier », « dans trois jours », "the day after tomorrow".
//!
//! No crate reads French days without a mistake: `duckling` 0.4 takes «
//! après-demain » for « demain » and « demain soir » for this evening.
//! `text2num` reads the numbers, and CLDR gives the names.
//!
//! A day is read only when every word is known: « la veille du 3 janvier » and
//! « jeudi en huit » are not read, and nothing is counted from them.

use text2num::{Language, replace_numbers_in_text};

use super::calendar_names::{month, weekday};
use super::day::is_tomorrow;
use super::words::fold;

/// What a user's words say of a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NamedDay {
    /// So many days, weeks, months or years after today, or before it
    /// (« hier »).
    FromToday(i16, Span),
    /// A day of the month: « le 3 janvier », « le 3 ».
    Date {
        /// From 1 to 31.
        day: i8,
        /// From 1 to 12, the user's or none.
        month: Option<i8>,
        /// The user's year.
        year: Option<i16>,
    },
    /// A weekday alone: « lundi ».
    Weekday,
}

/// What a day is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Span {
    /// « Trois jours ».
    Days,
    /// « Deux semaines ».
    Weeks,
    /// « Un mois ».
    Months,
    /// « Un an ».
    Years,
}

/// Words that change nothing before a day. All the words here are folded.
const LEADS: &[&str] = &["pour", "a", "au", "le", "ce", "for", "to", "on", "the"];

/// Parts of a day, and politeness, that change nothing after it.
const TAILS: &[&str] = &[
    "matin",
    "midi",
    "soir",
    "matinee",
    "morning",
    "afternoon",
    "evening",
    "stp",
    "svp",
    "please",
];

const YESTERDAY: &[&str] = &["hier", "yesterday"];

/// The day `text` says, and nothing else: `None` as soon as a word is unknown.
pub(super) fn read(text: &str) -> Option<NamedDay> {
    let words = words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut rest = words.as_slice();
    // « Le 3 », and not « 3 », which may be an hour.
    let mut led = false;
    while let [first, after @ ..] = rest
        && LEADS.contains(first)
    {
        led = ["le", "au", "the"].contains(first);
        rest = after;
    }
    loop {
        rest = match rest {
            // « Après-demain après-midi »
            [before @ .., "apres", "midi"] | [before @ .., "in", "the", _]
                if !before.is_empty() =>
            {
                before
            }
            [before @ .., last] if !before.is_empty() && TAILS.contains(last) => before,
            _ => break,
        };
    }
    match rest {
        [day] if is_tomorrow(day) => Some(NamedDay::FromToday(1, Span::Days)),
        [day] if YESTERDAY.contains(day) => Some(NamedDay::FromToday(-1, Span::Days)),
        ["apres", day] | ["day", "after", day] if is_tomorrow(day) => {
            Some(NamedDay::FromToday(2, Span::Days))
        }
        ["avant", "hier"] | ["day", "before", "yesterday"] => {
            Some(NamedDay::FromToday(-2, Span::Days))
        }
        ["dans" | "in", count, unit] => Some(NamedDay::FromToday(number(count)?, Span::of(unit)?)),
        [day] if weekday(day).is_some() => Some(NamedDay::Weekday),
        // « Vendredi 9 » may be Friday at nine: a weekday needs the month.
        [name, date @ ..] if weekday(name).is_some() => read_date(date, false),
        date => read_date(date, led),
    }
}

/// The length in « dans deux jours », "in a week": « deux jours », "a week".
pub(crate) fn length_from_today(text: &str) -> Option<&str> {
    let (first, length) = text.trim().split_once(char::is_whitespace)?;
    (["dans", "in"].contains(&first.to_lowercase().as_str())
        && matches!(read(text), Some(NamedDay::FromToday(..))))
    .then_some(length)
}

/// The day of the month `words` give; one with no month needs `led`, a word
/// that announces it.
fn read_date(words: &[&str], led: bool) -> Option<NamedDay> {
    let (words, year) = match words {
        [date @ .., year] if date.len() > 1 && year.len() == 4 => (date, Some(year.parse().ok()?)),
        _ => (words, None),
    };
    let (day, month) = match words {
        [day, "of", name] | [day, name] if month(name).is_some() => (day, month(name)),
        [name, day] => (day, Some(month(name)?)),
        [day] if day.contains('/') => {
            let mut parts = day.split('/');
            let (day, month, year) = (parts.next()?, parts.next()?, parts.next());
            // 3/1 is the 3rd of January in French, and "3/1" the 1st of March.
            return (led && parts.next().is_none())
                .then(|| {
                    date(
                        day,
                        Some(month.parse().ok()?),
                        year.map(str::parse).transpose().ok()?,
                    )
                })
                .flatten();
        }
        [day] if led && year.is_none() => (day, None),
        _ => return None,
    };
    date(day, month, year)
}

fn date(day: &str, month: Option<i8>, year: Option<i16>) -> Option<NamedDay> {
    // The « à » of « janvier à midi » is no first of January.
    let day = ordinal(day)
        .and_then(|day| i8::try_from(day).ok())
        .filter(|day| (1..=31).contains(day))?;
    (month.is_none_or(|month| (1..=12).contains(&month)) && year.is_none_or(|year| year >= 1000))
        .then_some(NamedDay::Date { day, month, year })
}

impl Span {
    fn of(word: &str) -> Option<Self> {
        Some(match word {
            "jour" | "jours" | "day" | "days" => Self::Days,
            "semaine" | "semaines" | "week" | "weeks" => Self::Weeks,
            "mois" | "month" | "months" => Self::Months,
            "an" | "ans" | "annee" | "annees" | "year" | "years" => Self::Years,
            _ => return None,
        })
    }
}

/// The count `word` is, "a week" included. A thousand days or more is no
/// reminder.
fn number(word: &str) -> Option<i16> {
    if ["un", "une", "a", "one"].contains(&word) {
        return Some(1);
    }
    ordinal(word)
}

/// The number written in digits in `word`, « 1er » and "3rd" included.
fn ordinal(word: &str) -> Option<i16> {
    let digits = word.trim_end_matches(|c: char| !c.is_ascii_digit());
    ["", "er", "st", "nd", "rd", "th"]
        .contains(&&word[digits.len()..])
        .then(|| digits.parse().ok())
        .flatten()
        .filter(|number| *number < 1000)
}

/// The words of `text`, folded, their numbers in digits.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut text = split(&fold(text))
        .into_iter()
        .fold(String::new(), |mut text, word| {
            // « Le 20 sept » is no « 20 7 ».
            let dated = word == "sept"
                && text
                    .split(' ')
                    .rfind(|word| !word.is_empty())
                    .is_some_and(|last| last.starts_with(|first: char| first.is_ascii_digit()));
            text.push_str(if dated { "septembre" } else { word });
            text.push(' ');
            text
        });
    for language in [Language::french(), Language::english()] {
        text = replace_numbers_in_text(&text, &language, 0.0);
    }
    split(&text)
        .into_iter()
        // `text2num` leaves « neuf » alone where it may mean « new ».
        .map(|word| if word == "neuf" { "9" } else { word }.to_owned())
        .collect()
}

/// The words of `text`: « 3/1 » is one.
pub(super) fn split(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '/')
        .filter(|word| !word.is_empty())
        .collect()
}

#[cfg(test)]
mod tests;
