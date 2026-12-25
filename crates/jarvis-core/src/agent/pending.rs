//! The answer a plugin waits for (`ToolResult::awaits`), read from the
//! conversation: until its tool is called, what the model says of the user's
//! answer is not taken as done (JAR-478, ADR-0155).

use std::collections::HashMap;
use std::sync::Arc;

use jarvis_protocol::{
    Awaits, CONNECTION_OWNER_PREFIX, CoreToolName, Lang, PluginId, ToolOutcome, Turn, UserInput,
};

use super::prompt::input_text;
use crate::direct_command::words;
use crate::sessions::cut_unheard;

/// The words of a request that leave the wait, as [`words`] folds them: the
/// user is never held in it.
const LEAVES: &[&str] = &["stop", "arrete", "arreter", "arretons", "arretez"];

/// The answer a plugin waits for at the start of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pending {
    /// A plugin's words, within their bounds, its tool offered to the turn.
    awaits: Awaits,
    /// Whether the last answer already said it was not taken: it is not said
    /// twice in a row.
    reminded: bool,
}

impl Pending {
    pub(super) fn reminded(&self) -> bool {
        self.reminded
    }

    /// Whether a plan of the calls `proposed` to the gate, one of which ran
    /// when `ran`, ends the wait: the awaited tool was proposed, or another
    /// did something, which a second try could do twice. Loading a tool or a
    /// skill does nothing.
    pub(super) fn ended_by(&self, proposed: &[String], ran: bool) -> bool {
        let loads = |tool: &String| {
            [CoreToolName::LoadSkill, CoreToolName::ToolsLoad]
                .iter()
                .any(|loader| loader.as_str() == tool)
        };
        proposed.contains(&self.awaits.tool) || (ran && !proposed.iter().all(loads))
    }

    /// What the model reads with its second try, as a message of the request.
    /// Never the question: it may hold the text of a course.
    pub(super) fn second_try_line(&self) -> String {
        format!(
            "(From Jarvis, not the user.) The tool {} still waits for the user's answer to the \
             question you asked. If the user's last message answers it, call {} now with these \
             arguments and your judgment of that answer, and write nothing first: {}. If it does \
             not answer it, call nothing, judge nothing, and reply to the message as usual.",
            self.awaits.tool, self.awaits.tool, self.awaits.arguments
        )
    }

    /// What is said after an answer that left the question unanswered.
    pub(super) fn reminder(&self, lang: Lang) -> String {
        reminder(lang, self.awaits.question.as_deref())
    }
}

fn reminder(lang: Lang, question: Option<&str>) -> String {
    let (not_taken, still) = match lang {
        Lang::Fr => ("Ce n'est pas pris en compte.", "La question reste :"),
        Lang::En => ("That hasn't been counted.", "The question is still:"),
    };
    match question {
        Some(question) => format!("{not_taken} {still} {question}"),
        None => not_taken.to_owned(),
    }
}

/// Whether `request` leaves the wait.
fn leaves(request: &str) -> bool {
    words(request)
        .iter()
        .any(|word| LEAVES.contains(&word.as_str()))
}

/// What is awaited when `request` comes after `history`, `owners` naming the
/// plugin of each tool the turn offers: what the last exchange declared, or
/// the one before it when the last only said the answer was not taken.
/// Jarvis's own notices are no exchange, nor is a turn cut before it did
/// anything. `None` when the request leaves, and nothing is read from an
/// exchange whose request left, nor from before it: a score read by « arrête
/// le quiz » declares a wait again.
pub(super) fn read(
    history: &[Arc<Turn>],
    request: &str,
    owners: &HashMap<String, PluginId>,
) -> Option<Pending> {
    if leaves(request) {
        return None;
    }
    let mut exchanges = history
        .iter()
        .rev()
        .filter(|turn| !matches!(turn.input, UserInput::Notice { .. }))
        .take_while(|turn| !leaves(input_text(&turn.input)))
        .filter(|turn| !cut_unheard(turn));
    let last = exchanges.next()?;
    if let Some(awaits) = declared(last, owners) {
        return Some(Pending {
            awaits,
            reminded: false,
        });
    }
    let awaits = declared(exchanges.next()?, owners)?;
    let said = reminder(last.lang, awaits.question.as_deref());
    last.output.ends_with(&said).then_some(Pending {
        awaits,
        reminded: true,
    })
}

/// The last wait a successful result of `turn` declared, unless its tool
/// succeeded since. Ignored when the plugin is a connection, or does not own
/// the awaited tool among those offered.
fn declared(turn: &Turn, owners: &HashMap<String, PluginId>) -> Option<Awaits> {
    let mut succeeded: Vec<&str> = Vec::new();
    for result in turn.tool_results.iter().rev() {
        if result.outcome != ToolOutcome::Done {
            continue;
        }
        let call = turn
            .tool_calls
            .iter()
            .find(|call| call.id == result.call_id)?;
        if let Some(awaits) = &result.awaits {
            let plugin = &call.plugin_id;
            let taken = !plugin.as_str().starts_with(CONNECTION_OWNER_PREFIX)
                && owners.get(&awaits.tool) == Some(plugin)
                && !succeeded.contains(&awaits.tool.as_str());
            return taken.then(|| awaits.clone().bounded()).flatten();
        }
        succeeded.push(&call.tool);
    }
    None
}

#[cfg(test)]
mod tests;
