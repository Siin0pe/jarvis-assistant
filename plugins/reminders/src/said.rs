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
//! A delay (« dans dix minutes ») counts from now, whatever date the model
//! worked out, and a delay with no unit is asked for (`delay`).
//!
//! An hour given with no day is for the next time it comes (`next_time`).
//!
//! The weekday they name is checked against the date of a one-time reminder.

mod delay;
mod next_time;
mod weekday;
mod words;

use jiff::ZonedDateTime;
use jiff::civil::{Date, DateTime, Weekday};
use serde::Deserialize;

use self::delay::Delay;
use self::words::normalize;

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
    /// A delay is a number alone: « un minuteur de dix ».
    #[error(
        "Not created: the user gave a number alone. Ask the user whether it is minutes or hours, \
         and create nothing until they answer."
    )]
    Unit,
    /// The time of a timer is neither a delay nor an hour.
    #[error(
        "Not created: timeSaid gives no delay that can be read. Call the tool again now with the \
         delay the user gave and its unit, such as \"10 minutes\" or \"1 h 30\"; if they gave \
         none, ask them how long."
    )]
    Unread,
}

/// Why the date the model worked out is not the day the user's words give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WrongDay {
    /// The date is not on the weekday the user said.
    #[error(
        "nothing was changed: you wrote a wrong date in \"at\": {at} is a {found:?}, the user \
         said {said:?}. The user made no mistake: work out \"at\" again from today and call the \
         tool again now, without asking."
    )]
    Weekday {
        /// The date the model gave.
        at: Date,
        /// The weekday of that date.
        found: Weekday,
        /// The weekday the user said.
        said: Weekday,
    },
    /// The user gave an hour and no day, and the date is not the next time
    /// that hour comes: the model chose the day alone.
    #[error(
        "nothing was changed: \"at\" is another day than the next time that hour comes, and \
         daySaid is empty. Call the tool again now, without asking: if the user gave a day, copy \
         their words for it in daySaid; if they gave none, \"at\" is {next}."
    )]
    NotNext {
        /// The next time the hour comes, in the reminder's time zone.
        next: DateTime,
    },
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

    /// Whether the words leave a delay counted from now: none, « aujourd'hui »
    /// or « maintenant ».
    fn is_now(&self) -> bool {
        let text = normalize(&self.0);
        split(&text).iter().all(|word| NOW_WORDS.contains(word))
    }
}

/// Words of a day that is the present: « là, maintenant », « tout de suite ».
const NOW_WORDS: &[&str] = &[
    "aujourd",
    "hui",
    "là",
    "maintenant",
    "tout",
    "de",
    "suite",
    "dès",
    "à",
    "partir",
    "immédiatement",
    "today",
    "right",
    "now",
    "immediately",
];

/// The user's own words for the time of day or delay, copied by the model
/// (`timeSaid`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct SaidTime(String);

impl SaidTime {
    /// Whether the words carry no time of day and no delay in minutes or hours:
    /// either empty, or naming only a day with no time mark.
    fn is_missing(&self) -> bool {
        let text = normalize(self.0.trim());
        let words = split(&text);
        words.is_empty() || (names_a_day(&words) && !has_time_mark(&text, &words))
    }

    /// Whether the words give an hour of the clock and no day.
    fn is_hour_alone(&self) -> bool {
        let text = normalize(&self.0);
        !names_a_day(&split(&text)) && next_time::is_clock_hour(&text)
    }
}

/// Whether a normalized text gives a day or an hour a timer may start or end
/// at, or a delay before it starts (« dix minutes dans une heure »).
fn gives_a_start(text: &str) -> bool {
    let words = split(text);
    names_a_day(&words)
        || has_colon_time(text)
        || next_time::is_clock_hour(text)
        || words.iter().skip(1).any(|word| STARTS.contains(word))
        || words
            .first()
            .is_some_and(|word| ["jusqu", "until", "à", "at"].contains(word))
}

/// Words that say when a timer starts or ends, after its length or its hour.
const STARTS: &[&str] = &[
    "dans", "in", "ici", "jusqu", "until", "clock", "après", "avant", "after", "before",
];

/// The words of a normalized text.
fn split(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect()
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

    /// The moment a delay ends, counted from `now`, when that is what the user
    /// gave to be reminded of `text`: the date `at` the model worked out was up
    /// to a minute short, and nothing checked it (JAR-526). `None` when they
    /// gave an hour or a day: `at` is then the date.
    ///
    /// # Errors
    ///
    /// [`MissingWhen::Unit`] when the delay is a number alone, and
    /// [`MissingWhen::Unread`] when a timer has neither a delay nor a start.
    pub(crate) fn delayed(
        self,
        text: &str,
        at: Option<DateTime>,
        now: &ZonedDateTime,
    ) -> Result<Option<ZonedDateTime>, MissingWhen> {
        let Some(time) = self.time else {
            return Ok(None);
        };
        let time = normalize(&time.0);
        let timer = delay::names_a_timer(&normalize(text)) || delay::names_a_timer(&time);
        let read = delay::read(&time, timer);
        let now_or_soon = self.day.is_none_or(SaidDay::is_now);
        // « Demain à neuf » is an hour of the clock.
        if read == Some(Delay::NoUnit) && (timer || now_or_soon) {
            return Err(MissingWhen::Unit);
        }
        if !now_or_soon {
            return Ok(None);
        }
        let length = match read {
            Some(Delay::Of(length)) => length,
            Some(Delay::OrClock(length))
                if timer
                    && !at.is_some_and(|at| delay::is_the_clock_of(length, at, now.datetime())) =>
            {
                length
            }
            None if timer && !gives_a_start(&time) => return Err(MissingWhen::Unread),
            Some(Delay::OrClock(_) | Delay::NoUnit) | None => return Ok(None),
        };
        Ok(delay::after(now, length))
    }

    /// Checks the date `at` the model worked out for a one-time reminder
    /// against the user's words, at the local time `now`.
    ///
    /// # Errors
    ///
    /// [`WrongDay::Weekday`] when the user named another weekday,
    /// [`WrongDay::NotNext`] when they gave an hour with no day and `at`
    /// is not the next time it comes.
    pub(crate) fn check_date(self, at: DateTime, now: DateTime) -> Result<(), WrongDay> {
        let day = self.day.map(|day| day.0.as_str());
        let time = self.time.map(|time| time.0.as_str());
        if let Some(said) = weekday::contradicted(day.into_iter().chain(time), at) {
            return Err(WrongDay::Weekday {
                at: at.date(),
                found: at.weekday(),
                said,
            });
        }
        if self.day.is_some_and(SaidDay::is_empty)
            && self.time.is_some_and(SaidTime::is_hour_alone)
            && let Some(next) = next_time::contradicted(at, now)
        {
            return Err(WrongDay::NotNext { next });
        }
        Ok(())
    }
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
