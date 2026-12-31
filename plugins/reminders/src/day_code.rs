//! The day and the time as the model writes them, in codes that hold in any
//! language: the plugin works out the date, never the model (JAR-708).

use std::time::Duration;

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::{SignedDuration, ToSpan as _, ZonedDateTime};

use crate::error::RemindersError;
use crate::model::{DayName, Repeat};
use crate::said::{delay_after, weekday};

/// When the codes of a call ring.
#[derive(Debug, Clone)]
pub(crate) enum Moment {
    /// At this local date and time.
    At(DateTime),
    /// A duration after now, to the second.
    After(ZonedDateTime),
}

impl Moment {
    /// Its local date and time.
    pub(crate) fn datetime(&self) -> DateTime {
        match self {
            Self::At(at) => *at,
            Self::After(ends) => ends.datetime(),
        }
    }
}

/// The day `code` names on `today`: `today`, `tomorrow`, `+3`, a weekday or a
/// date. A weekday is the first one from `start` on.
pub(crate) fn day(code: &str, today: Date, start: Date) -> Option<Date> {
    let code = code.trim().to_lowercase();
    if code == "today" {
        return Some(today);
    }
    if code == "tomorrow" {
        return today.tomorrow().ok();
    }
    if let Some(ahead) = code.strip_prefix('+') {
        let ahead: u16 = ahead.parse().ok()?;
        return today.checked_add(i64::from(ahead).days()).ok();
    }
    if let Some(weekday) = weekday::alone(&code) {
        return start.yesterday().ok()?.nth_weekday(1, weekday).ok();
    }
    let date: Date = code.parse().ok()?;
    if date >= today {
        return Some(date);
    }
    // The model writes this year's 4 January at the end of December.
    date.checked_add(1.year())
        .ok()
        .filter(|date| *date >= today)
}

/// Whether `repeat`, on `days`, rings on chosen weekdays only.
pub(crate) fn picks_weekdays(repeat: Repeat, days: &[DayName]) -> bool {
    repeat == Repeat::Weekdays || repeat == Repeat::Weekly && !days.is_empty()
}

/// `code` for the first ring of `repeat` on `days`: a weekday among several is
/// left out, so the repeat's next day comes first.
pub(crate) fn first_day<'a>(code: &'a str, repeat: Repeat, days: &[DayName]) -> &'a str {
    if picks_weekdays(repeat, days) && weekday::alone(&code.trim().to_lowercase()).is_some() {
        ""
    } else {
        code
    }
}

/// `at`, moved to the first day from it that `repeat` on `days` rings on: a
/// new start rings as it stands.
pub(crate) fn on_repeat(at: DateTime, repeat: Repeat, days: &[DayName]) -> DateTime {
    if !picks_weekdays(repeat, days) {
        return at;
    }
    let rings_on = |day: Weekday| match repeat {
        Repeat::Weekdays => !matches!(day, Weekday::Saturday | Weekday::Sunday),
        _ => days.iter().any(|name| Weekday::from(*name) == day),
    };
    std::iter::successors(Some(at), |at| at.checked_add(1.day()).ok())
        .take(7)
        .find(|at| rings_on(at.weekday()))
        .unwrap_or(at)
}

/// A duration written for words that give a day or an hour.
pub(crate) fn duration_beside_words() -> RemindersError {
    invalid(
        "the user gave a day or an hour, and \"time\" is a duration: write the hour as \"15:00\" and the day in \"day\"",
    )
}

/// When the codes `day_code` and `time_code` of a call made at `now` ring,
/// `None` when both are empty. `kept` is the date of the reminder being
/// changed, whose day stands for an empty `day_code`, and `keeps_time` its
/// hour for an empty `time_code`. With no day, an hour is the next time it
/// comes; a weekday whose hour has passed today is next week's.
///
/// # Errors
///
/// [`RemindersError::Invalid`] when a code cannot be read, or an hour is
/// missing.
pub(crate) fn moment(
    day_code: &str,
    time_code: &str,
    now: &ZonedDateTime,
    kept: Option<DateTime>,
    keeps_time: bool,
) -> Result<Option<Moment>, RemindersError> {
    let (day_code, time_code) = (day_code.trim(), time_code.trim());
    if day_code.is_empty() && time_code.is_empty() {
        return Ok(None);
    }
    let today = now.date();
    let read =
        |start: Date| {
            // A date stands as written, so a past one is refused, not moved.
            let written = day_code.parse::<Date>().ok();
            written.or_else(|| day(day_code, today, start)).ok_or_else(|| {
            invalid(
                "\"day\" must be \"today\", \"tomorrow\", \"+3\", a weekday as \"thursday\" or \
                 a date as \"2026-12-31\"",
            )
        })
        };
    if time_code.starts_with(['P', 'p']) {
        if !day_code.is_empty() && read(today)? != today {
            return Err(invalid(
                "a duration in \"time\" counts from now: write an hour as \"15:00\" for another day",
            ));
        }
        let length = time_code
            .parse::<SignedDuration>()
            .ok()
            .filter(SignedDuration::is_positive)
            .and_then(|length| Duration::try_from(length).ok())
            .and_then(|length| delay_after(now, length));
        return length
            .map(|ends| Some(Moment::After(ends)))
            .ok_or_else(|| invalid("\"time\" is no duration like \"PT10M\" or \"PT1H30M\""));
    }
    let time = if time_code.is_empty() {
        kept.filter(|_| keeps_time)
            .map(DateTime::time)
            .ok_or_else(|| invalid("\"time\" is missing: write it as \"15:00\" or \"PT10M\""))?
    } else {
        time_code
            .parse::<Time>()
            .map_err(|_unread| invalid("\"time\" must be \"15:00\" or a duration as \"PT10M\""))?
    };
    // The present minute is not past, as `Store::create` reads it.
    let is_past = |at: DateTime| {
        at.checked_add(1.minute())
            .is_ok_and(|end| end <= now.datetime())
    };
    let at = if day_code.is_empty() {
        let kept = kept
            .map(|kept| kept.date().to_datetime(time))
            .filter(|at| !is_past(*at));
        let next = || {
            let at = today.to_datetime(time);
            if is_past(at) {
                // Only past the year 9999.
                at.checked_add(1.day()).unwrap_or(at)
            } else {
                at
            }
        };
        kept.unwrap_or_else(next)
    } else {
        let mut at = read(today)?.to_datetime(time);
        if is_past(at)
            && weekday::alone(day_code).is_some()
            && let Ok(tomorrow) = today.tomorrow()
        {
            at = read(tomorrow)?.to_datetime(time);
        }
        at
    };
    Ok(Some(Moment::At(at)))
}

/// A code the model wrote wrong.
fn invalid(why: &str) -> RemindersError {
    RemindersError::Invalid(format!(
        "nothing was changed: {why}. Call the tool again now."
    ))
}

#[cfg(test)]
mod tests;
