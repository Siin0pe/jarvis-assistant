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
use super::next_time::ORDINAL_ENDINGS;
use super::span::Span;
use super::words::fold;
use super::{en, fr};
use crate::heard::heard;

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

heard! {
    /// Words that change nothing before a day. All the words here are folded.
    BEFORE_A_DAY: &'static str;
    /// Those that make a number a day of the month: « le 3 ».
    THE: &'static str;
    /// Parts of a day, and politeness, that change nothing after it.
    AFTER_A_DAY: &'static str;
    /// Parts of a day in several words: « après-midi », "in the morning".
    pub(super) PARTS_OF_A_DAY: &'static [&'static str];
    YESTERDAY: &'static str;
    /// Words that put « demain » off by a day.
    A_DAY_LATER: &'static [&'static str];
    /// Words that put « hier » back by a day.
    A_DAY_EARLIER: &'static [&'static str];
    /// Words before a length counted from today: « dans trois jours ».
    FROM_TODAY: &'static str;
    /// What a day is counted in.
    SPANS: (&'static str, Span);
    /// The count one, "a week" included.
    ONE: &'static str;
    /// Words between a day and its month: "the 3rd of January".
    OF_A_MONTH: &'static str;
    /// How `text2num` reads the numbers of each language.
    NUMBERS: fn() -> Language;
}

/// The day `text` says, and nothing else: `None` as soon as a word is unknown.
pub(super) fn read(text: &str) -> Option<NamedDay> {
    let words = words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut rest = words.as_slice();
    // « Le 3 », and not « 3 », which may be an hour.
    let mut led = false;
    while let [first, after @ ..] = rest
        && BEFORE_A_DAY.contains(first)
    {
        led = THE.contains(first);
        rest = after;
    }
    // « Après-demain après-midi »
    while let Some(before) = without_its_part(rest) {
        rest = before;
    }
    if let Some((day, before)) = rest.split_last()
        && let Some(count) = beside_today(before, day)
    {
        return Some(NamedDay::FromToday(count, Span::Days));
    }
    match rest {
        [from, count, unit] if FROM_TODAY.contains(from) => {
            Some(NamedDay::FromToday(number(count)?, Span::of(unit)?))
        }
        [day] if weekday(day).is_some() => Some(NamedDay::Weekday),
        // « Vendredi 9 » may be Friday at nine: a weekday needs the month.
        [name, date @ ..] if weekday(name).is_some() => read_date(date, false),
        date => read_date(date, led),
    }
}

/// `words` without the part of a day, or the politeness, that ends them.
fn without_its_part<'a, 'b>(words: &'b [&'a str]) -> Option<&'b [&'a str]> {
    PARTS_OF_A_DAY
        .iter()
        .find_map(|part| words.strip_suffix(*part))
        .or_else(|| {
            let (last, before) = words.split_last()?;
            AFTER_A_DAY.contains(last).then_some(before)
        })
        .filter(|before| !before.is_empty())
}

/// How many days after today `day` is, with the words `before` it: « demain »,
/// « après-demain », « hier », « avant-hier ».
fn beside_today(before: &[&str], day: &str) -> Option<i16> {
    let (count, further) = if is_tomorrow(day) {
        (1, &A_DAY_LATER)
    } else if YESTERDAY.contains(&day) {
        (-1, &A_DAY_EARLIER)
    } else {
        return None;
    };
    if before.is_empty() {
        return Some(count);
    }
    further.contains(&before).then_some(2 * count)
}

/// The length in « dans deux jours », "in a week": « deux jours », "a week".
pub(crate) fn length_from_today(text: &str) -> Option<&str> {
    let (first, length) = text.trim().split_once(char::is_whitespace)?;
    (FROM_TODAY.contains(&first.to_lowercase().as_str())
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
        [day, of, name] if OF_A_MONTH.contains(of) && month(name).is_some() => (day, month(name)),
        [day, name] if month(name).is_some() => (day, month(name)),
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
        let (_, span) = SPANS.iter().find(|(name, _)| *name == word)?;
        Some(*span)
    }
}

/// The count `word` is, "a week" included. A thousand days or more is no
/// reminder.
fn number(word: &str) -> Option<i16> {
    if ONE.contains(&word) {
        return Some(1);
    }
    ordinal(word)
}

/// The number written in digits in `word`, « 1er » and "3rd" included.
fn ordinal(word: &str) -> Option<i16> {
    let digits = word.trim_end_matches(|c: char| !c.is_ascii_digit());
    let ending = &word[digits.len()..];
    (ending.is_empty() || ORDINAL_ENDINGS.contains(&ending))
        .then(|| digits.parse().ok())
        .flatten()
        .filter(|number| *number < 1000)
}

/// The words of `text`, folded, their numbers in digits.
pub(super) fn words(text: &str) -> Vec<String> {
    let mut text = split(&fold(text))
        .into_iter()
        .fold(String::new(), |mut text, word| {
            let dated = word == fr::SEPT.0
                && text
                    .split(' ')
                    .rfind(|word| !word.is_empty())
                    .is_some_and(|last| last.starts_with(|first: char| first.is_ascii_digit()));
            text.push_str(if dated { fr::SEPT.1 } else { word });
            text.push(' ');
            text
        });
    for language in NUMBERS.iter() {
        text = replace_numbers_in_text(&text, &language(), 0.0);
    }
    split(&text)
        .into_iter()
        .map(|word| if word == fr::NINE { "9" } else { word }.to_owned())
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
