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
//! A day they name is counted here, whatever date the model wrote (`calendar`).
//!
//! The weekday they name is checked against the date of a one-time reminder.

mod beside;
mod calendar;
mod calendar_names;
pub(crate) mod day;
mod delay;
mod en;
mod fr;
pub(crate) mod in_one_go;
pub(crate) mod named_day;
mod next_time;
mod refusal;
mod span;
pub(crate) mod weekday;
mod words;

use crate::heard::heard;
use crate::said_length::{self, Change, SaidLength, Shift, Unit};
use jiff::ToSpan as _;
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use serde::Deserialize;

use self::day::{names_a_day, names_a_day_but_today, names_another_time};
pub(crate) use self::delay::after as delay_after;
use self::named_day::NamedDay;
pub use self::refusal::{MissingWhen, WrongDay};
use self::words::{normalize, split};

heard! {
    /// Words that end an hour of the clock: "nine o'clock".
    CLOCK_PHRASES: &'static [&'static str];
    /// Words that open a time with an hour: « à neuf ».
    AT_LEADS: &'static str;
    /// What makes that word open no hour: « à peu près ».
    NO_HOUR_AFTER_AT: &'static str;
    /// What separates a length from what it is for.
    PURPOSES: &'static str;
    /// Marks of half a day with dots.
    DOTTED_MERIDIEMS: &'static str;
}

/// The user's own words for the day, copied by the model (`daySaid`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct SaidDay(String);

impl SaidDay {
    /// Whether the user gave no day words.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }

    /// Whether the words leave a length counted from now: they name no other
    /// day than `today` and no other part of it, or they count from now.
    fn is_now(&self, today: i8) -> bool {
        let text = normalize(&self.0);
        said_length::says_from_now(&text)
            || said_length::read(&text, true).is_some()
            || !names_another_time(&text, today)
    }

    /// Whether the words are a length from now, which the model wrote as a day.
    fn is_a_length(&self) -> bool {
        said_length::says_from_now(&self.0)
            && matches!(said_length::read(&self.0, true), Some(SaidLength::Of(_)))
    }
}

/// The user's own words for the time of day or delay, copied by the model
/// (`timeSaid`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct SaidTime(String);

impl SaidTime {
    /// Whether the user gave no time words.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }

    /// The time they add or take off, when they say it for sure.
    pub(crate) fn shift(&self) -> Option<Shift> {
        said_length::shift(&self.0)
    }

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
        || ends_with_clock_phrase(&words)
        || STARTS.iter().any(|start| {
            text.split_once(start)
                .is_some_and(|(_, after)| next_time::is_clock_hour(after))
        })
        || words
            .iter()
            .skip_while(|word| Unit::of(word).is_none())
            .collect::<Vec<_>>()
            .windows(3)
            .any(|near| {
                // « Dans dix minutes, non, dans vingt » is no start.
                !CORRECTIONS.contains(near[0]) && LATER.contains(near[1]) && !is_a_place(near[2])
            })
        || matches!(words[..], [lead, next, ..]
            if AT_LEADS.contains(&lead) && !NO_HOUR_AFTER_AT.contains(&next))
}

/// What is missing from a normalized `time` that holds no length read, if the
/// date `at` of the model would be kept for one nobody could read.
fn unread(time: &str, timer: bool, now_or_soon: bool, at: Option<DateTime>) -> Option<MissingWhen> {
    let start = gives_a_start(time);
    let colon = timer && now_or_soon && delay::colon_time_is_not(time, at);
    if colon || said_length::is_unread(time, timer, start) {
        return Some(MissingWhen::Unread);
    }
    (timer && now_or_soon && !start).then_some(MissingWhen::NoLength)
}

/// The words of `time` before what a length is for: « dix minutes », in « dix
/// minutes pour le gâteau de dimanche ».
fn length_words(time: &str) -> &str {
    PURPOSES
        .iter()
        .find_map(|purpose| time.split_once(purpose))
        .map(|(length, _)| length)
        .filter(|length| said_length::read(length, true).is_some())
        .unwrap_or(time)
}

heard! {
    /// Words that say when a timer starts or ends, before an hour: « dix minutes
    /// avant midi », and not « avant de partir ».
    STARTS: &'static str;

    /// Words that say when a timer starts after its length only: « dix minutes
    /// dans une heure », and not « un minuteur dans quelques minutes ».
    LATER: &'static str;

    /// Words before a second length that takes the place of the first.
    CORRECTIONS: &'static str;
}

/// Whether the word after « dans » starts a place: « dans le four ». A part of
/// the day (« dans la soirée ») is found with the days.
fn is_a_place(next: &str) -> bool {
    said_length::DAY_PARTS.contains(&next)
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

    /// Whether `text`, what the reminder is for, or the time words name a
    /// timer: « Minuteur pâtes », « un minuteur de dix minutes ».
    pub(crate) fn names_a_timer(self, text: &str) -> bool {
        std::iter::once(text)
            .chain(self.time.map(|time| time.0.as_str()))
            .any(said_length::names_a_timer)
    }

    /// Whether the time words add time or take some off: « rajoute cinq
    /// minutes », « dix minutes de moins ».
    pub(crate) fn adds_or_removes(self) -> bool {
        self.time.is_some_and(|time| {
            matches!(
                said_length::change(&time.0),
                Change::Added | Change::AddedUnsaid
            )
        })
    }

    /// How much time the words add or take off, when they say it for sure and
    /// name no other day than `today`: « à demain, une heure plus tard » is a
    /// new date.
    pub(crate) fn shift(self, today: i8) -> Option<Shift> {
        said_length::shift(&self.time?.0).filter(|_| self.day.is_none_or(|day| day.is_now(today)))
    }

    /// The moment the new length of a timer ends, counted from `now`, when the
    /// time words give the old one too: « passe de dix à vingt minutes ».
    pub(crate) fn replaced(self, now: &ZonedDateTime) -> Option<ZonedDateTime> {
        let length = said_length::new_length(&self.time?.0)?;
        delay::after(now, length)
    }

    /// Whether time words are given.
    pub(crate) const fn has_time(self) -> bool {
        self.time.is_some()
    }

    /// Whether the words name no day, nor a delay that may end on any day.
    pub(crate) fn leaves_the_day(self) -> bool {
        self.day.is_none_or(|day| day.0.trim().is_empty())
            && self
                .time
                .is_none_or(|time| time.0.trim().is_empty() || time.is_hour_alone())
    }

    /// Whether the words leave room for a duration: they name no day and no
    /// hour of the clock.
    pub(crate) fn allows_a_duration(self) -> bool {
        self.day
            .is_none_or(|day| day.0.trim().is_empty() || day.is_a_length())
            && self.time.is_none_or(|time| {
                let text = normalize(&time.0);
                !names_a_day(&split(&text)) && !next_time::is_clock_hour(&text)
            })
    }

    /// Whether the user asked for a day that comes back.
    pub(crate) fn comes_back(self) -> bool {
        self.day
            .is_some_and(|day| day::comes_back(&normalize(&day.0)))
    }

    /// Whether neither field is given.
    pub(crate) const fn is_absent(self) -> bool {
        self.day.is_none() && self.time.is_none()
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
        let missing_time = self.time.is_some_and(SaidTime::is_missing)
            && !self.day.is_some_and(SaidDay::is_a_length);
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
    /// [`MissingWhen::Unit`] when the delay is a number alone,
    /// [`MissingWhen::Unread`] when they gave a length that cannot be read,
    /// [`MissingWhen::NoLength`] when a timer has neither a length nor a
    /// start, and [`MissingWhen::NoStart`] when a length is for a later day.
    pub(crate) fn delayed(
        self,
        text: &str,
        at: Option<DateTime>,
        now: &ZonedDateTime,
    ) -> Result<Option<ZonedDateTime>, MissingWhen> {
        let Some(time) = self.time else {
            return Ok(None);
        };
        let mut time = normalize(&time.0);
        if let Some(day) = self.day.filter(|day| day.is_a_length())
            && matches!(
                said_length::read(&time, true),
                None | Some(SaidLength::NoUnit)
            )
            && split(&time).len() < 2
        {
            time = normalize(&day.0);
        }
        let timer = said_length::names_a_timer(text) || said_length::names_a_timer(&time);
        let now_or_soon = !names_a_day_but_today(length_words(&time))
            && (self.day.is_none_or(|day| day.is_now(now.day()))
                || said_length::says_from_now(&time));
        let length = match said_length::read(&time, timer) {
            // « Demain à neuf » is an hour of the clock.
            Some(SaidLength::NoUnit) if timer || now_or_soon => {
                return Err(if timer || !said_length::is_bare_number(&time) {
                    MissingWhen::Unit
                } else {
                    MissingWhen::HourOrDelay
                });
            }
            None => {
                return match unread(&time, timer, now_or_soon, at) {
                    Some(missing) => Err(missing),
                    None => Ok(None),
                };
            }
            Some(SaidLength::Of(_)) if !now_or_soon => return Err(MissingWhen::NoStart),
            Some(SaidLength::Of(length)) => length,
            Some(SaidLength::OrClock { length, purpose })
                if timer
                    && now_or_soon
                    && !at.is_some_and(|at| {
                        delay::is_the_clock_of(length, purpose, at, now.datetime())
                    }) =>
            {
                length
            }
            Some(SaidLength::OrClock { .. } | SaidLength::NoUnit) => return Ok(None),
        };
        Ok(delay::after(now, length))
    }

    /// The date of a one-time reminder, from the date `at` the model worked
    /// out and the user's words, at the local time `now`. A weekday said alone
    /// (« jeudi ») is counted here when `at` falls on another one or has
    /// passed: the model counted it wrong twice in a row (JAR-660). Any other
    /// day said (« demain », « le 3 janvier ») is counted here when its
    /// words and the hour's are all understood: the model gave the 1st of
    /// January for « demain ».
    ///
    /// # Errors
    ///
    /// [`WrongDay::Over`] when the day they said has passed,
    /// [`WrongDay::Weekday`] when the user named another weekday with more,
    /// [`WrongDay::LeftOut`] when `at` is on a past day and `daySaid` is empty,
    /// [`WrongDay::NotNext`] when they gave an hour with no day and `at`
    /// is not the next time it comes.
    pub(crate) fn date(self, at: DateTime, now: DateTime) -> Result<DateTime, WrongDay> {
        let day = self.day.map(|day| day.0.as_str());
        let time = self.time.map(|time| time.0.as_str());
        let alone = day.and_then(weekday::alone);
        // The present minute is not past: the model writes no seconds.
        let is_past = |at: DateTime| at.checked_add(1.minute()).is_ok_and(|end| end <= now);
        let past = is_past(at);
        if let Some(at) = calendar::counted(day, time, at, now) {
            return if is_past(at) {
                Err(WrongDay::Over)
            } else {
                Ok(at)
            };
        }
        if let Some(said) = alone.filter(|_| past) {
            return Ok(weekday::next(said, at.time(), now).to_datetime(at.time()));
        }
        if let Some(said) = weekday::contradicted(day.into_iter().chain(time), at) {
            let next = weekday::next(said, at.time(), now);
            if alone.is_some() {
                return Ok(next.to_datetime(at.time()));
            }
            return Err(WrongDay::Weekday {
                at: at.date(),
                found: at.weekday(),
                said,
                next,
            });
        }
        // « Le 3 janvier », written with this year and left out of the words.
        if at.date() < now.date() && self.time.is_some() && self.day.is_none_or(SaidDay::is_empty) {
            return Err(WrongDay::LeftOut {
                at: at.date(),
                next: next_time::next(at, now),
            });
        }
        if self.day.is_some_and(SaidDay::is_empty)
            && self.time.is_some_and(SaidTime::is_hour_alone)
            && let Some(next) = next_time::contradicted(at, now)
        {
            return Err(WrongDay::NotNext { next });
        }
        Ok(at)
    }
}

/// Whether `day`, or `time` with no `day`, holds a day counted by `calendar`:
/// not a weekday, which the model's date only corrects.
pub(crate) fn holds_a_day(day: &str, time: &str) -> bool {
    let named = if day.trim().is_empty() {
        match beside::read(time) {
            beside::Beside::Day(named) => Some(named),
            _ => None,
        }
    } else {
        named_day::read(day)
    };
    named.is_some_and(|named| named != NamedDay::Weekday)
}

heard! {
    /// Words that by themselves name a time of day or a sub-day delay unit, in
    /// French and English.
    TIME_WORDS: &'static str;

    /// Short units that mark a time or delay when immediately following digits
    /// (attached, like `9h` / `9h30` / `30min`, or as the next word, like `9 h`).
    DIGIT_TIME_UNITS: &'static str;

    /// Words that announce a clock hour, in French and English: « à 9 », « vers
    /// huit », "at nine", "half past nine".
    HOUR_LEADS: &'static str;

    /// Numbers said as words that may follow one of [`HOUR_LEADS`].
    HOUR_WORDS: &'static str;
}

/// Whether `words` holds one of [`CLOCK_PHRASES`].
fn ends_with_clock_phrase(words: &[&str]) -> bool {
    CLOCK_PHRASES
        .iter()
        .any(|phrase| words.windows(phrase.len()).any(|window| window == *phrase))
}

/// Whether `text` / `words` contains any mark of a time of day or a delay in
/// seconds, minutes or hours.
fn has_time_mark(text: &str, words: &[&str]) -> bool {
    if has_colon_time(text) || has_dotted_meridiem(text) {
        return true;
    }
    // « 10 minuttes »; a letter alone is no unit.
    let names_time =
        |word: &&str| TIME_WORDS.contains(word) || word.len() > 1 && Unit::of(word).is_some();
    if words.iter().any(names_time) {
        return true;
    }
    if ends_with_clock_phrase(words) {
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
    for mark in &*DOTTED_MERIDIEMS {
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
