//! When a new reminder first rings: the model's `day` and `time` codes, else
//! the date the window wrote.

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
    // The window writes `at`; the model writes codes, and leaves empty what
    // the user did not give.
    if arguments.at.is_none() {
        let no_day = arguments.repeat.needs_day() && arguments.day.trim().is_empty();
        let missing = match (no_day, arguments.time.trim().is_empty()) {
            (false, false) => None,
            (false, true) => Some(RemindersError::NoTime),
            (true, false) => Some(RemindersError::NoDay),
            (true, true) => Some(RemindersError::NoDayNorTime),
        };
        if let Some(missing) = missing {
            return Ok(Err(missing));
        }
    }
    let days = arguments.days.as_slice();
    let day = day_code::first_day(&arguments.day, arguments.repeat, days);
    let at = match day_code::moment(day, &arguments.time, now, None) {
        Err(wrong) => return Ok(Err(wrong)),
        Ok(Some(Moment::After(ends))) => {
            return Ok(Ok(First {
                at: day_code::on_repeat(ends.datetime(), arguments.repeat, days),
                delayed: (arguments.repeat == Repeat::Once).then_some(ends),
            }));
        }
        Ok(Some(Moment::At(at))) => day_code::on_repeat(at, arguments.repeat, days),
        Ok(None) => match arguments.at.as_deref().map(model::parse_at) {
            Some(at) => at.map_err(|error| invalid(&error))?,
            None => return Ok(Err(RemindersError::NoTime)),
        },
    };
    Ok(Ok(First { at, delayed: None }))
}
