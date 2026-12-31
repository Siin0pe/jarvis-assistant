//! The date a change gives a reminder, out of the model's codes: time added or
//! taken off moves the end it has, a duration counts from now, and a day or an
//! hour left empty is kept. The window writes the date itself.

use jiff::ZonedDateTime;
use jiff::civil::DateTime;

use super::args::UpdateArgs;
use crate::day_code::{self, Moment, Shift};
use crate::error::RemindersError;
use crate::model::{self, Reminder, Repeat};
use crate::store;

/// When a changed reminder rings.
#[derive(Debug)]
pub(super) enum NewDate {
    /// As before.
    Kept,
    /// At this local date and time.
    At(DateTime),
    /// This delay after now.
    Counted(ZonedDateTime),
    /// The time it had, moved by what is added or taken off.
    Shifted(ZonedDateTime),
}

/// The date `arguments` give `reminder` at `now_ms`, keeping the day or the
/// hour their codes leave empty.
///
/// # Errors
///
/// [`RemindersError::Invalid`] when a code or a date cannot be read,
/// [`RemindersError::Repeats`] when time is added to a reminder that repeats,
/// [`RemindersError::Rung`] when it has rung,
/// [`RemindersError::NothingLeft`] when more is taken off than is left, and
/// the errors of the reminder's stored date or time zone.
pub(super) fn new_date(
    reminder: &Reminder,
    arguments: &UpdateArgs,
    now_ms: u64,
) -> Result<NewDate, RemindersError> {
    let repeat = arguments.repeat.unwrap_or(reminder.repeat);
    let zone = arguments.time_zone.as_ref().unwrap_or(&reminder.time_zone);
    if let Some(shift) = day_code::shift(&arguments.time)? {
        if !arguments.day.trim().is_empty() {
            return Err(RemindersError::Invalid(
                "nothing was changed: time added or taken off takes no \"day\". Call the tool \
                 again now, with \"day\" empty."
                    .into(),
            ));
        }
        if repeat != Repeat::Once {
            return Err(RemindersError::Repeats);
        }
        return shifted(reminder, shift, &model::local(now_ms, zone)?);
    }
    let written = || match arguments.at.as_deref() {
        Some(at) => model::parse_at(at).map(NewDate::At),
        None => Ok(NewDate::Kept),
    };
    let days = arguments.days.as_deref().unwrap_or(&reminder.days);
    // The model sends the pattern again as it was: that is no new one.
    let new_pattern = repeat != reminder.repeat || days != reminder.days.as_slice();
    // New weekdays with no code still need a first day among them.
    let restarts = new_pattern && arguments.at.is_none() && day_code::picks_weekdays(repeat, days);
    if arguments.day.trim().is_empty() && arguments.time.trim().is_empty() && !restarts {
        return written();
    }
    let now = model::local(now_ms, zone)?;
    let kept = if reminder.repeat == Repeat::Once {
        match store::next_ms(reminder)? {
            Some(next) => model::local(next, zone)?.datetime(),
            None => reminder.start()?,
        }
    } else {
        // The rule's day and hour: a postponed ring is not a new start.
        let start = reminder.start()?;
        match reminder.next_after(reminder.last_rung_ms)? {
            Some(next) => model::local(next, zone)?.date().to_datetime(start.time()),
            None => start,
        }
    };
    let day = if new_pattern {
        day_code::first_day(&arguments.day, repeat, days)
    } else {
        &arguments.day
    };
    // A new pattern is counted from today: the old rule's next date would
    // pass over its first days.
    let kept = if new_pattern && day_code::picks_weekdays(repeat, days) {
        now.date().to_datetime(kept.time())
    } else {
        kept
    };
    // A weekday left out with no hour keeps the reminder's.
    let time = if day.is_empty() && arguments.time.trim().is_empty() {
        kept.time().to_string()
    } else {
        arguments.time.clone()
    };
    Ok(match day_code::moment(day, &time, &now, Some(kept))? {
        None => return written(),
        Some(Moment::After(ends)) if repeat == Repeat::Once => NewDate::Counted(ends),
        Some(Moment::After(ends)) => {
            NewDate::At(day_code::on_repeat(ends.datetime(), repeat, days))
        }
        // A day named for the next ring is the user's, on or off the pattern.
        Some(Moment::At(at)) if !new_pattern && !day.is_empty() && at >= now.datetime() => {
            NewDate::At(at)
        }
        Some(Moment::At(at)) => NewDate::At(day_code::on_repeat(at, repeat, days)),
    })
}

/// When `reminder` rings once moved by `shift`, to the second: the model read
/// its end to the minute, or an older one (JAR-526).
fn shifted(
    reminder: &Reminder,
    shift: Shift,
    now: &ZonedDateTime,
) -> Result<NewDate, RemindersError> {
    let Some(next) = store::next_ms(reminder)? else {
        return Err(RemindersError::Rung);
    };
    let zone = now.time_zone().iana_name().unwrap_or(&reminder.time_zone);
    let rings = model::local(next, zone)?;
    // One due and not yet shown counts from now.
    let from = if rings > *now { &rings } else { now };
    let moved = if shift.less {
        from.checked_sub(shift.length)
    } else {
        from.checked_add(shift.length)
    };
    moved
        .ok()
        .filter(|moved| moved > now)
        .map(NewDate::Shifted)
        .ok_or(RemindersError::NothingLeft)
}
