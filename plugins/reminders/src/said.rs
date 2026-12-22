//! The day and time words the user actually said (`daySaid`, `timeSaid`),
//! checked before a reminder is created so the model cannot silently invent a
//! missing date or time (JAR-426).
//!
//! Two rules apply when the caller supplies these fields (the reminders window
//! leaves them out and is not checked):
//! 1. An empty `timeSaid` means no time was given; an empty `daySaid` on a
//!    monthly or yearly reminder means no day was given.
//! 2. A `timeSaid` that names only a day (such as « demain », « dans trois
//!    jours », « lundi », « tomorrow », « in three days ») with no time mark
//!    means no time was given. When in doubt, the call is accepted.
//!
//! The weekday they name is checked against the date of a one-time reminder.

mod weekday;

use jiff::civil::{DateTime, Weekday};
use serde::Deserialize;

/// Which part of the reminder's date or time the user left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MissingWhen {
    /// The user gave no time of day and no delay in minutes or hours.
    #[error("Not created: the user gave no time. Ask the user for it, and propose none.")]
    Time,
    /// A monthly or yearly reminder has no day of the month or year.
    #[error("Not created: the user gave no day. Ask the user for it, and propose none.")]
    Day,
    /// Neither the day (for a monthly or yearly reminder) nor the time was
    /// given.
    #[error(
        "Not created: the user gave no day and no time. Ask the user for it, and propose none."
    )]
    DayAndTime,
}

/// The user's own words for the day, copied by the model (`daySaid`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct SaidDay(String);

impl SaidDay {
    /// Whether the user gave no day words.
    fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }
}

/// The user's own words for the time of day or delay, copied by the model
/// (`timeSaid`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct SaidTime(String);

impl SaidTime {
    /// Whether the words carry no time of day and no delay in minutes or hours:
    /// either empty, or naming only a day with no time mark.
    fn is_missing(&self) -> bool {
        let trimmed = self.0.trim();
        if trimmed.is_empty() {
            return true;
        }
        let text = normalize(trimmed);
        let words: Vec<&str> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        names_a_day(&words) && !has_time_mark(&text, &words)
    }
}

/// The day and time words supplied on a `reminders.create` call, if any.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SaidWhen<'a> {
    day: Option<&'a SaidDay>,
    time: Option<&'a SaidTime>,
}

impl<'a> SaidWhen<'a> {
    /// Wraps the optional `daySaid` and `timeSaid` fields of a call.
    pub(crate) const fn new(day: Option<&'a SaidDay>, time: Option<&'a SaidTime>) -> Self {
        Self { day, time }
    }

    /// Checks that every required part was actually stated by the user.
    /// Absent fields (`None`) pass unchecked so the reminders window can call
    /// `reminders.create` with `{ text, at }` alone.
    ///
    /// # Errors
    ///
    /// [`MissingWhen`] naming whether the day, the time, or both are missing.
    pub(crate) fn check(self, day_required: bool) -> Result<(), MissingWhen> {
        let missing_day = day_required && self.day.is_some_and(SaidDay::is_empty);
        let missing_time = self.time.is_some_and(SaidTime::is_missing);
        match (missing_day, missing_time) {
            (false, false) => Ok(()),
            (false, true) => Err(MissingWhen::Time),
            (true, false) => Err(MissingWhen::Day),
            (true, true) => Err(MissingWhen::DayAndTime),
        }
    }

    /// The weekday the user named, when `at` falls on another one.
    pub(crate) fn other_weekday(self, at: DateTime) -> Option<Weekday> {
        let day = self.day.map(|day| day.0.as_str());
        let time = self.time.map(|time| time.0.as_str());
        weekday::contradicted(day.into_iter().chain(time), at)
    }
}

/// Lowercases and straightens apostrophes so words match regardless of case.
fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'")
}

/// Words that name a day, a weekday, a month or a multi-day period, in French
/// and English. « aujourd » comes from « aujourd'hui » once split on `'`;
/// « week » also covers « week-end » once split on `-`; « an » is left out so
/// the English article in « in an hour » never counts as a day.
const DAY_WORDS: &[&str] = &[
    // Relative days and multi-day periods, French.
    "demain",
    "aujourd",
    "jour",
    "jours",
    "journée",
    "journee",
    "journées",
    "journees",
    "semaine",
    "semaines",
    "mois",
    "ans",
    "année",
    "annee",
    "années",
    "annees",
    // Relative days and multi-day periods, English (and « week-end »).
    "today",
    "tomorrow",
    "day",
    "days",
    "week",
    "weeks",
    "weekend",
    "weekends",
    "weekday",
    "weekdays",
    "month",
    "months",
    "year",
    "years",
    // Weekdays, French.
    "lundi",
    "lundis",
    "mardi",
    "mardis",
    "mercredi",
    "mercredis",
    "jeudi",
    "jeudis",
    "vendredi",
    "vendredis",
    "samedi",
    "samedis",
    "dimanche",
    "dimanches",
    // Weekdays, English.
    "monday",
    "mondays",
    "tuesday",
    "tuesdays",
    "wednesday",
    "wednesdays",
    "thursday",
    "thursdays",
    "friday",
    "fridays",
    "saturday",
    "saturdays",
    "sunday",
    "sundays",
    // Months, French.
    "janvier",
    "février",
    "fevrier",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "aout",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
    "decembre",
    // Months, English.
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Words that by themselves name a time of day or a sub-day delay unit, in
/// French and English.
const TIME_WORDS: &[&str] = &[
    "heure", "heures", "minute", "minutes", "seconde", "secondes", "midi", "minuit", "hour",
    "hours", "second", "seconds", "noon", "midnight", "am", "pm",
];

/// Short units that mark a time or delay when immediately following digits
/// (attached, like `9h` / `9h30` / `30min`, or as the next word, like `9 h`).
const DIGIT_TIME_UNITS: &[&str] = &[
    "h", "hr", "hrs", "min", "mins", "mn", "sec", "secs", "s", "am", "pm",
];

/// Words that announce a clock hour, in French and English: « à 9 », « vers
/// huit », "at nine", "half past nine".
const HOUR_LEADS: &[&str] = &["à", "vers", "at", "around", "past"];

/// Numbers said as words that may follow one of [`HOUR_LEADS`].
const HOUR_WORDS: &[&str] = &[
    "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze",
    "douze", "one", "two", "three", "four", "five", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "half", "quarter",
];

/// Whether `words` contains at least one day, weekday, month or multi-day word.
fn names_a_day(words: &[&str]) -> bool {
    words.iter().any(|word| DAY_WORDS.contains(word))
        || words.windows(2).any(|pair| pair == ["un", "an"])
}

/// Whether `text` / `words` contains any mark of a time of day or a delay in
/// seconds, minutes or hours.
fn has_time_mark(text: &str, words: &[&str]) -> bool {
    if has_colon_time(text) || has_dotted_meridiem(text) {
        return true;
    }
    if words.iter().any(|word| TIME_WORDS.contains(word)) {
        return true;
    }
    if words.windows(2).any(|pair| pair == ["o", "clock"]) {
        return true;
    }
    if words.iter().any(|word| is_attached_digit_time(word)) {
        return true;
    }
    words.windows(2).any(|pair| {
        (is_digits(pair[0]) && DIGIT_TIME_UNITS.contains(&pair[1]))
            || (HOUR_LEADS.contains(&pair[0])
                && (is_digits(pair[1]) || HOUR_WORDS.contains(&pair[1])))
    })
}

/// Whether `text` holds a `HH:MM` clock mark (`9:00`, `14:30`).
fn has_colon_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.windows(4).enumerate().any(|(i, _)| {
        bytes[i].is_ascii_digit()
            && bytes[i + 1] == b':'
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
    })
}

/// Whether `text` holds `a.m.` / `p.m.` (with or without the trailing dot) as
/// its own mark.
fn has_dotted_meridiem(text: &str) -> bool {
    for mark in ["a.m", "p.m"] {
        for (at, _) in text.match_indices(mark) {
            let before = text[..at].chars().next_back();
            let after = text[at + mark.len()..].chars().next();
            let left_ok = before.is_none_or(|c| !c.is_alphabetic());
            let right_ok = after.is_none_or(|c| !c.is_alphanumeric());
            if left_ok && right_ok {
                return true;
            }
        }
    }
    false
}

/// Whether `word` is digits followed directly by a time unit (`9h`, `14h30`,
/// `9am`, `30min`, `10mn`).
fn is_attached_digit_time(word: &str) -> bool {
    let split = word
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(word.len());
    if split == 0 || split == word.len() {
        return false;
    }
    let suffix = &word[split..];
    if let Some(rest) = suffix.strip_prefix('h')
        && (rest.is_empty() || is_digits(rest))
    {
        return true;
    }
    DIGIT_TIME_UNITS.contains(&suffix)
}

/// Whether `word` is one or more ASCII digits.
fn is_digits(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests;
