//! A length the user said, « dans dix minutes », counted from now, so the
//! reminder rings that long after and not at the date the model worked out
//! (JAR-526). `crate::said_length` reads it.

use std::time::Duration;

use jiff::civil::DateTime;
use jiff::{ToSpan as _, ZonedDateTime};

use super::words::{MERIDIEMS, split};
use super::{en, fr};
use crate::heard::heard;

heard! {
    /// Words before a time of the clock.
    BEFORE_AN_HOUR: &'static str;
}

/// Whether `length`, read as an hour of the clock, is the one of `at`, today
/// at `now`: « 18 h 30 » for a date at 18:30, « six heures » for one at 18:00.
/// A timer never ends tomorrow at « two », for « deux heures ». Without
/// « pour » (`purpose`), only an hour past noon is one of the clock: « trois
/// heures » is a length, whatever date the model wrote.
pub(super) fn is_the_clock_of(
    length: Duration,
    purpose: bool,
    at: DateTime,
    now: DateTime,
) -> bool {
    let said = length.as_secs() / 60;
    (purpose || said >= 13 * 60)
        && at.date() == now.date()
        && said < 24 * 60
        && is_the_hour_of(said, at)
}

/// Whether the time `text` writes with a colon is another one than that of
/// `at`: « 1:30 » for a timer is a length, unless it rings at that hour. With
/// no `at` to compare, « à 18:30 » is an hour.
pub(super) fn colon_time_is_not(text: &str, at: Option<DateTime>) -> bool {
    let Some((before, after)) = text.split_once(':') else {
        return false;
    };
    let on_the_clock = split(before)
        .iter()
        .any(|word| BEFORE_AN_HOUR.contains(word))
        || split(after).iter().any(|word| MERIDIEMS.contains(word));
    if at.is_none() && on_the_clock {
        return false;
    }
    let hour = before
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|hour| hour.parse::<u64>().ok());
    let minute = after.get(..2).and_then(|minute| minute.parse::<u64>().ok());
    hour.zip(minute).is_some_and(|(hour, minute)| {
        !at.is_some_and(|at| is_the_hour_of(hour.saturating_mul(60) + minute, at))
    })
}

/// Whether `minutes` since midnight, or since noon, is the time of `at`.
fn is_the_hour_of(minutes: u64, at: DateTime) -> bool {
    let of_at = u64::from(at.hour().unsigned_abs()) * 60 + u64::from(at.minute().unsigned_abs());
    minutes == of_at || minutes < 12 * 60 && minutes + 12 * 60 == of_at
}

/// The moment `length` after `now`, to the second.
pub(crate) fn after(now: &ZonedDateTime, length: Duration) -> Option<ZonedDateTime> {
    let at = now.checked_add(length).ok()?;
    at.checked_sub(i64::from(at.subsec_nanosecond()).nanoseconds())
        .ok()
}

#[cfg(test)]
mod tests;
