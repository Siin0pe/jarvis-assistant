//! The date a change gives a reminder: a timer is counted again from now, out
//! of the user's own words, and any other reminder takes the model's date.

use jiff::ZonedDateTime;
use jiff::civil::DateTime;

use super::args::UpdateArgs;
use crate::error::RemindersError;
use crate::model::{self, Reminder, Repeat};

/// When a changed reminder rings.
#[derive(Debug)]
pub(super) enum NewDate {
    /// As before.
    Kept,
    /// At the date the model wrote.
    At(DateTime),
    /// This delay after now.
    Counted(ZonedDateTime),
}

/// The date `arguments` give `reminder`, at `now_ms`.
///
/// # Errors
///
/// [`RemindersError::Unchanged`] or [`RemindersError::NoNewDate`] when the
/// user's words give no date and the model wrote none,
/// [`RemindersError::Relative`] when they add time to a timer or take some
/// off, and the errors of a date the model wrote wrong.
pub(super) fn new_date(
    reminder: &Reminder,
    arguments: &UpdateArgs,
    now_ms: u64,
) -> Result<NewDate, RemindersError> {
    let at = arguments.at.as_deref().map(model::parse_at);
    let said = arguments.said();
    if said.is_absent() {
        return Ok(match at.transpose()? {
            Some(at) => NewDate::At(at),
            None => NewDate::Kept,
        });
    }
    let zone = arguments.time_zone.as_ref().unwrap_or(&reminder.time_zone);
    let now = model::local(now_ms, zone)?;
    let once = arguments.repeat.unwrap_or(reminder.repeat) == Repeat::Once;
    // The stored text or the new one: a timer renamed stays one.
    let timer = std::iter::once(&reminder.text)
        .chain(&arguments.text)
        .find(|text| said.names_a_timer(text));
    if once && let Some(text) = timer {
        if said.adds_or_removes() {
            return Err(RemindersError::Relative);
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
        if once {
            said.check_date(at, now.datetime())?;
        }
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
