//! What the model wrote in `daySaid` and `timeSaid`, checked against what the
//! user said before a reminder is made or changed (ADR-0182): the day, the
//! number and unit of a delay (`delay.rs`), and the change of a running timer
//! (`change.rs`). The core sends the words; the reminders window sends none,
//! and writes neither field.

mod change;
mod day;
mod delay;
mod request;

use std::borrow::Cow;

use jarvis_protocol::SaidTurn;
use serde_json::{Map, Value};

use self::change::Moved;
use self::day::DAY_SAID;
use crate::names::RemindersTool;

/// What the model reads for words with nothing to check them against.
const NOTHING_SAID: &str = "Not run: what the user said did not come with this call, so daySaid and \
     timeSaid cannot be checked. Nothing was created or changed. Tell the user so.";

/// What the model reads for a day the user did not say. It never repeats it.
const DAY_NOT_SAID: &str = "Not run: the user never said the day you wrote in daySaid. Nothing was \
     created or changed. Copy there the user's own words for the day, or leave it empty when they gave none: \
     \"day\" is then empty too, and the hour is the next time it comes; a change of an existing \
     reminder keeps its day. Call the tool again now, without asking.";

/// Checks the call of `tool` with `arguments` against `turns`, what the user
/// said, the newest first, and writes there the user's own words for the day
/// (`day.rs`), and for the time they add, take off or give whole.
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
    if day::made_up(arguments, turns) {
        return Err(Cow::Borrowed(DAY_NOT_SAID));
    }
    day::write(tool, arguments, turns);
    match change::moved(tool, arguments, turns) {
        Moved::Right => Ok(()),
        Moved::Wrong(told) => Err(told),
        Moved::Rewrite { words, keeps_at } => {
            arguments.insert(delay::TIME_SAID.to_owned(), Value::String(words));
            if !keeps_at {
                for date in ["at", "day", "time"] {
                    arguments.remove(date);
                }
            }
            Ok(())
        }
        Moved::Untold => {
            delay::made_up(tool, arguments, turns).map_or(Ok(()), |told| Err(Cow::Borrowed(told)))
        }
    }
}

#[cfg(test)]
mod tests;
