//! The day of a call, against the user's words: refused when they never said
//! it, and put back in `daySaid` when the model changed it or left it out.

use jarvis_protocol::SaidTurn;
use jiff::civil::{DateTime, Time};
use serde_json::{Map, Value};

use super::delay::TIME_SAID;
use super::request::{self, Part};
use crate::model::parse_at;
use crate::names::RemindersTool;
use crate::said::day::{self, Day};
use crate::said::{holds_a_day, in_one_go, named_day};

/// The argument that holds the user's own words for the day.
pub(super) const DAY_SAID: &str = "daySaid";

/// Whether `daySaid` says « tomorrow » or « the day after » for a request that
/// does not say the same day. Asked « rappelle-moi à quinze heures » in the
/// morning, the model wrote « demain » there and gave the next day's date
/// (JAR-526).
pub(super) fn made_up(arguments: &Map<String, Value>, turns: &[SaidTurn]) -> bool {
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

/// Writes in `arguments` the user's words for the day, where the plugin would
/// count another one from the model's, or none.
pub(super) fn write(tool: RemindersTool, arguments: &mut Map<String, Value>, turns: &[SaidTurn]) {
    // The plugin counts the day of a one-time reminder alone.
    if !["", "once"].contains(&text(arguments, "repeat")) {
        return;
    }
    if let Some(words) = from_another(tool, arguments, turns) {
        arguments.insert(DAY_SAID.to_owned(), Value::String(words));
    } else if tool == RemindersTool::Create {
        write_left_out(arguments, turns);
    }
}

/// The words that count from another day than today, when the model wrote ones
/// that the plugin counts: « demain » for « le lendemain » of a party, « le 3
/// janvier » for « la veille », « dans deux jours » for « repousse-le de deux
/// jours ». Counted, they would replace the model's right date.
fn from_another(
    tool: RemindersTool,
    arguments: &Map<String, Value>,
    turns: &[SaidTurn],
) -> Option<String> {
    let written = text(arguments, DAY_SAID);
    if !holds_a_day(written, text(arguments, TIME_SAID)) {
        return None;
    }
    let words = request::parts(turns).into_iter().find_map(|part| {
        let (Part::Said(text) | Part::Asked(text)) = part;
        day::from_another(text)
    });
    // A change may move the reminder by that length: its words do not tell.
    words.or_else(|| {
        named_day::length_from_today(written)
            .filter(|_| tool == RemindersTool::Update)
            .map(str::to_owned)
    })
}

/// Writes the day and the hour the model left out, when the newest message says
/// both in one go and its hour is the one the model wrote.
fn write_left_out(arguments: &mut Map<String, Value>, turns: &[SaidTurn]) {
    let left_out = |name| text(arguments, name).trim().is_empty();
    let (no_day, no_time) = (left_out(DAY_SAID), left_out(TIME_SAID));
    if !no_day && !no_time {
        return;
    }
    let Some(said) = turns.first().and_then(|turn| in_one_go::read(&turn.said)) else {
        return;
    };
    let hour = text(arguments, "time")
        .parse::<Time>()
        .ok()
        .or_else(|| parse_at(text(arguments, "at")).ok().map(DateTime::time));
    if hour != Some(said.time) {
        return;
    }
    if no_day {
        arguments.insert(DAY_SAID.to_owned(), Value::String(said.day));
    }
    if no_time {
        arguments.insert(TIME_SAID.to_owned(), Value::String(said.hour));
    }
}

/// The text of the argument `name`, empty when there is none.
fn text<'a>(arguments: &'a Map<String, Value>, name: &str) -> &'a str {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
}
