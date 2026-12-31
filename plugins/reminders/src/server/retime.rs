//! The date a change gives a reminder, out of the user's own words: time added
//! or taken off moves the end it has, a timer's new length is counted from now,
//! and any other change of a reminder takes the hour of the model's date, on the
//! day the user named (`said/calendar.rs`) or on the model's.

use crate::said_length::Shift;
use jiff::ZonedDateTime;
use jiff::civil::DateTime;

use super::args::UpdateArgs;
use crate::day_code::{self, Moment};
use crate::error::RemindersError;
use crate::model::{self, Reminder, Repeat};
use crate::said::WrongDay;
use crate::store;

/// When a changed reminder rings.
#[derive(Debug)]
pub(super) enum NewDate {
    /// As before.
    Kept,
    /// At the date the model wrote.
    At(DateTime),
    /// This delay after now.
    Counted(ZonedDateTime),
    /// The time it had, moved by what the user adds or takes off.
    Shifted(ZonedDateTime),
}

/// Writes in `arguments` the date their codes give `reminder` at `now_ms`,
/// keeping the day or the hour they leave empty, and returns the instant a
/// duration ends.
///
/// # Errors
///
/// [`RemindersError::Invalid`] when a code cannot be read, and the errors of
/// the reminder's stored date or time zone.
pub(super) fn write_at(
    reminder: &Reminder,
    arguments: &mut UpdateArgs,
    now_ms: u64,
) -> Result<Option<ZonedDateTime>, RemindersError> {
    let repeat = arguments.repeat.unwrap_or(reminder.repeat);
    let days = arguments.days.as_deref().unwrap_or(&reminder.days);
    // The model sends the pattern again as it was: that is no new one.
    let new_pattern = repeat != reminder.repeat || days != reminder.days.as_slice();
    // New weekdays with no code still need a first day among them.
    let restarts = new_pattern && arguments.at.is_none() && day_code::picks_weekdays(repeat, days);
    if arguments.day.trim().is_empty() && arguments.time.trim().is_empty() && !restarts {
        return Ok(None);
    }
    let zone = arguments.time_zone.as_ref().unwrap_or(&reminder.time_zone);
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
    // Words for an hour with no code for it: the old hour would be wrong.
    let keeps_time = !arguments.said().has_time();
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
    let time = if day.is_empty() && arguments.time.trim().is_empty() && keeps_time {
        kept.time().to_string()
    } else {
        arguments.time.clone()
    };
    let moment = day_code::moment(day, &time, &now, Some(kept), keeps_time)?;
    let Some(moment) = moment else {
        return Ok(None);
    };
    let (at, ends) = match moment {
        Moment::After(_) if !arguments.said().allows_a_duration() => {
            return Err(day_code::duration_beside_words());
        }
        Moment::After(ends) => (
            day_code::on_repeat(ends.datetime(), repeat, days),
            (repeat == Repeat::Once).then_some(ends),
        ),
        // A day named for the next ring is the user's, on or off the pattern.
        Moment::At(at) if !new_pattern && !day.is_empty() && at >= now.datetime() => (at, None),
        Moment::At(at) => (day_code::on_repeat(at, repeat, days), None),
    };
    arguments.at = Some(at.to_string());
    Ok(ends)
}

/// The date `arguments` give `reminder`, at `now_ms`.
///
/// # Errors
///
/// [`RemindersError::Unchanged`] or [`RemindersError::NoNewDate`] when the
/// user's words give no date and the model wrote none,
/// [`RemindersError::Relative`] when they add time to a timer or take some
/// off without saying how much for sure, [`RemindersError::Repeats`] when they
/// do so to a reminder that repeats, [`RemindersError::Rung`] when the timer
/// has rung, [`RemindersError::NothingLeft`] when they take
/// off more than is left, [`RemindersError::EarlierDay`] when the date goes to
/// an earlier day nobody said, and the errors of a date the model wrote wrong.
pub(super) fn new_date(
    reminder: &Reminder,
    arguments: &UpdateArgs,
    now_ms: u64,
) -> Result<NewDate, RemindersError> {
    let at = arguments.at.as_deref().map(model::parse_at);
    let said = arguments.said();
    // The window, which has no such field, may set any reminder again.
    let words = arguments.day_said.is_some() || arguments.time_said.is_some();
    if words
        && (said.has_time() || at.is_some())
        && reminder.is_a_timer()
        && store::next_ms(reminder)?.is_none()
    {
        return Err(RemindersError::Rung);
    }
    let new_days = arguments.days.is_some() || arguments.repeat.is_some();
    if let Some(Ok(at)) = &at
        && said.leaves_the_day()
        && !(new_days
            && day_code::picks_weekdays(
                arguments.repeat.unwrap_or(reminder.repeat),
                arguments.days.as_deref().unwrap_or(&reminder.days),
            ))
    {
        stays_on_its_day(reminder, *at, now_ms)?;
    }
    if said.is_absent() {
        return Ok(match at.transpose()? {
            Some(at) => NewDate::At(at),
            None => NewDate::Kept,
        });
    }
    let zone = arguments.time_zone.as_ref().unwrap_or(&reminder.time_zone);
    let now = model::local(now_ms, zone)?;
    let once = arguments.repeat.unwrap_or(reminder.repeat) == Repeat::Once;
    if let Some(shift) = said.shift(now.day()) {
        return if once {
            shifted(reminder, shift, &now)
        } else {
            Err(RemindersError::Repeats)
        };
    }
    // The stored text or the new one: a timer renamed stays one.
    let timer = std::iter::once(&reminder.text)
        .chain(&arguments.text)
        .find(|text| said.names_a_timer(text));
    if timer.is_some() && said.adds_or_removes() {
        return Err(RemindersError::Relative);
    }
    if once && let Some(text) = timer {
        if let Some(ends) = said.replaced(&now) {
            return Ok(NewDate::Counted(ends));
        }
        let written = at.as_ref().and_then(|at| at.as_ref().ok()).copied();
        if let Some(ends) = said
            .delayed(text, written, &now)
            .map_err(RemindersError::Unchanged)?
        {
            return Ok(NewDate::Counted(ends));
        }
    }
    if let Some(at) = at.transpose()? {
        let at = if once {
            match said.date(at, now.datetime()) {
                // The day kept is the reminder's, not the next one.
                Err(wrong @ WrongDay::LeftOut { .. }) => {
                    stays_on_its_day(reminder, at, now_ms)?;
                    return Err(wrong.into());
                }
                date => date?,
            }
        } else {
            at
        };
        return Ok(NewDate::At(at));
    }
    let moved =
        arguments.time_zone.is_some() || arguments.repeat.is_some() || arguments.days.is_some();
    // A new repeat or zone given with a new time needs its date: kept, it would
    // ring at the old one and say it was updated.
    let keeps = if moved {
        !said.has_time()
    } else {
        arguments.text.is_some()
    };
    if timer.is_some() || !keeps {
        return Err(RemindersError::NoNewDate);
    }
    Ok(NewDate::Kept)
}

/// Refuses `at` on a day before the one `reminder` rings on. The window only
/// moves a reminder later.
fn stays_on_its_day(reminder: &Reminder, at: DateTime, now_ms: u64) -> Result<(), RemindersError> {
    let Some(next) = store::next_ms(reminder)?.filter(|next| *next > now_ms) else {
        return Ok(());
    };
    let day = model::local(next, &reminder.time_zone)?.date();
    if at.date() < day {
        return Err(RemindersError::EarlierDay(day));
    }
    Ok(())
}

/// When `reminder` rings once moved by `shift`, to the second: the model read
/// its end to the minute, or an older one (JAR-526). One that has rung counts
/// from `now`.
fn shifted(
    reminder: &Reminder,
    shift: Shift,
    now: &ZonedDateTime,
) -> Result<NewDate, RemindersError> {
    let rings = store::next_ms(reminder)?
        .map(|next| {
            model::local(
                next,
                now.time_zone().iana_name().unwrap_or(&reminder.time_zone),
            )
        })
        .transpose()?
        .filter(|rings| rings > now);
    let from = rings.as_ref().unwrap_or(now);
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
