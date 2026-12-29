//! What the model wrote in `daySaid` and `timeSaid`, checked against what the
//! user said before a reminder is made or changed (ADR-0180): the day, the
//! number and unit of a delay (`delay.rs`), and the change of a running timer
//! (`change.rs`). The core sends the words; the reminders window sends none,
//! and writes neither field.

mod change;
mod delay;
mod request;

use std::borrow::Cow;

use jarvis_protocol::SaidTurn;
use serde_json::{Map, Value};

use self::change::Moved;
use crate::names::RemindersTool;
use crate::said::day::{self, Day};

/// The argument that holds the user's own words for the day.
const DAY_SAID: &str = "daySaid";

/// What the model reads for words with nothing to check them against.
const NOTHING_SAID: &str = "Not run: what the user said did not come with this call, so daySaid and \
     timeSaid cannot be checked. Nothing was created or changed. Tell the user so.";

/// What the model reads for a day the user did not say. It never repeats it.
const DAY_NOT_SAID: &str = "Not run: the user never said the day you wrote in daySaid. Nothing was \
     created or changed. Copy there the user's own words for the day, or leave it empty when they gave none: \
     \"at\" is then the next time that hour comes, today when it is still ahead; a change of an \
     existing reminder keeps its day in \"at\". Call the tool again now, without asking.";

/// Checks the call of `tool` with `arguments` against `turns`, what the user
/// said, the newest first, and writes there the user's own words for the time
/// they add, take off or give whole.
///
/// # Errors
///
/// What the model reads for a call that must not run.
pub(crate) fn check(
    tool: RemindersTool,
    arguments: &mut Map<String, Value>,
    turns: &[SaidTurn],
) -> Result<(), Cow<'static, str>> {
    if !matches!(
        tool,
        RemindersTool::Create | RemindersTool::Update | RemindersTool::Snooze
    ) {
        return Ok(());
    }
    if turns.is_empty() {
        let words = [DAY_SAID, delay::TIME_SAID];
        return if words.iter().any(|name| arguments.contains_key(*name)) {
            Err(Cow::Borrowed(NOTHING_SAID))
        } else {
            Ok(())
        };
    }
    if day_made_up(arguments, turns) {
        return Err(Cow::Borrowed(DAY_NOT_SAID));
    }
    match change::moved(tool, arguments, turns) {
        Moved::Right => Ok(()),
        Moved::Wrong(told) => Err(told),
        Moved::Rewrite { words, keeps_at } => {
            arguments.insert(delay::TIME_SAID.to_owned(), Value::String(words));
            if !keeps_at {
                arguments.remove("at");
            }
            Ok(())
        }
        Moved::Untold => {
            delay::made_up(tool, arguments, turns).map_or(Ok(()), |told| Err(Cow::Borrowed(told)))
        }
    }
}

/// Whether `daySaid` says « tomorrow » or « the day after » for a request that
/// does not say the same day. Asked « rappelle-moi à quinze heures » in the
/// morning, the model wrote « demain » there and gave the next day's date
/// (JAR-526).
fn day_made_up(arguments: &Map<String, Value>, turns: &[SaidTurn]) -> bool {
    arguments
        .get(DAY_SAID)
        .and_then(Value::as_str)
        .is_some_and(|written| {
            [Day::Tomorrow, Day::AfterTomorrow].into_iter().any(|day| {
                let named = |text: &str| day::names(text, day);
                named(written) && !request::says(turns, named, named)
            })
        })
}

#[cfg(test)]
mod tests;
