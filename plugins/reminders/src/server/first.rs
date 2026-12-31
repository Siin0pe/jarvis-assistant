//! When a new reminder first rings: a delay the plugin reads in the user's
//! words, else the model's `day` and `time` codes, else the date the window
//! wrote.

use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use rmcp::model::ErrorData;

use super::args::CreateArgs;
use super::invalid;
use crate::day_code::{self, Moment};
use crate::error::RemindersError;
use crate::model::{self, Repeat};

/// The first ring of a new reminder.
pub(super) struct First {
    /// Its local date and time.
    pub(super) at: DateTime,
    /// The instant a delay ends.
    pub(super) delayed: Option<ZonedDateTime>,
}

/// The first ring `arguments` give, at the local time `now`, or why the
/// reminder is not created.
///
/// # Errors
///
/// `invalid_params` when the date written is no date.
pub(super) fn date(
    arguments: &CreateArgs,
    now: &ZonedDateTime,
) -> Result<Result<First, RemindersError>, ErrorData> {
    let days = arguments.days.as_slice();
    let day = day_code::first_day(&arguments.day, arguments.repeat, days);
    let code = day_code::moment(day, &arguments.time, now, None, false);
    let written = arguments.at.as_deref().map(model::parse_at);
    let once = arguments.repeat == Repeat::Once;
    if once {
        let hint = match &code {
            Ok(Some(moment)) => Some(moment.datetime()),
            _ => written.as_ref().and_then(|at| at.as_ref().ok()).copied(),
        };
        // A delay read in the user's words goes before the codes.
        match arguments.said().delayed(&arguments.text, hint, now) {
            Ok(Some(ends)) => {
                return Ok(Ok(First {
                    at: ends.datetime(),
                    delayed: Some(ends),
                }));
            }
            Ok(None) => {}
            Err(missing) => return Ok(Err(missing.into())),
        }
    }
    let at = match code {
        Err(wrong) => return Ok(Err(wrong)),
        Ok(Some(Moment::After(ends))) => {
            if !arguments.said().allows_a_duration() {
                return Ok(Err(day_code::duration_beside_words()));
            }
            return Ok(Ok(First {
                at: day_code::on_repeat(ends.datetime(), arguments.repeat, days),
                delayed: once.then_some(ends),
            }));
        }
        Ok(Some(Moment::At(at))) => day_code::on_repeat(at, arguments.repeat, days),
        Ok(None) => match written {
            Some(at) => at.map_err(|error| invalid(&error))?,
            None => return Ok(Err(RemindersError::NoNewDate)),
        },
    };
    let at = if once {
        arguments
            .said()
            .date(at, now.datetime())
            .map_err(Into::into)
    } else {
        Ok(at)
    };
    Ok(at.map(|at| First { at, delayed: None }))
}
