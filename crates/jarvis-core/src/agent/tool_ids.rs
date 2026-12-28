//! An identifier the model passes must come from a tool: a call that names
//! a reminder to cancel by an id no tool result of the turn holds is not
//! run, so an id the model made up never reaches the plugin (ADR-0112).

use std::collections::HashMap;

use jarvis_protocol::{ChatMessage, ToolCall, ToolCallId};
use serde_json::Value;

use super::ports::PlanGate;

/// `call` when every argument `gate` says is an id (`PlanGate::ids`)
/// appeared in a tool result of `messages`, else why not, for the model to
/// read.
pub(super) fn checked(
    gate: &dyn PlanGate,
    call: ToolCall,
    messages: &[ChatMessage],
) -> Result<ToolCall, String> {
    let pointers = gate.ids(&call);
    by_pointers(call, &pointers, messages)
}

/// `call` when every argument at `pointers` appeared in a tool result of
/// `messages`, else why not. An argument left out is the tool's to refuse.
fn by_pointers(
    call: ToolCall,
    pointers: &[String],
    messages: &[ChatMessage],
) -> Result<ToolCall, String> {
    for pointer in pointers {
        let id = match call.arguments.pointer(pointer) {
            None => continue,
            Some(Value::String(id)) => id.clone(),
            Some(other) => other.to_string(),
        };
        if !messages.iter().any(|message| holds(message, &id)) {
            return Err(format!(
                "the id {id:?} of {} is in no tool result of this request: \
                 call the tool that lists them first, then use an id it gave",
                call.tool
            ));
        }
    }
    Ok(call)
}

/// For each of `calls` that names an object by an id, the object's name in
/// the tool results of `messages`, for the card to say.
pub(super) fn names(
    gate: &dyn PlanGate,
    calls: &[ToolCall],
    messages: &[ChatMessage],
) -> HashMap<ToolCallId, String> {
    calls
        .iter()
        .filter_map(|call| {
            let name = name_by_pointers(call, &gate.ids(call), messages)?;
            Some((call.id.clone(), name.to_owned()))
        })
        .collect()
}

/// The name of the one object `call` names by an id: what a listing's line
/// writes between « » right after the id (« - r1: « Rendez-vous » (once) »).
/// `None` when no line names it, or two lines name it differently: a card
/// never shows a name it is not sure of.
fn name_by_pointers<'m>(
    call: &ToolCall,
    pointers: &[String],
    messages: &'m [ChatMessage],
) -> Option<&'m str> {
    let [pointer] = pointers else { return None };
    let id = call.arguments.pointer(pointer)?.as_str()?;
    let mut names = messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.lines()),
            _ => None,
        })
        .flatten()
        .filter_map(|line| name_in(line, id));
    let name = names.next()?;
    names.all(|other| other == name).then_some(name)
}

/// The name `line` of a listing gives to `id`.
fn name_in<'l>(line: &'l str, id: &str) -> Option<&'l str> {
    let quoted = line
        .strip_prefix("- ")?
        .strip_prefix(id)?
        .strip_prefix(": « ")?;
    // The last « » » ends the name, which may quote a word itself.
    let (name, _) = quoted.rsplit_once(" »")?;
    let name = name.trim();
    (!name.is_empty()).then_some(name)
}

/// Whether `message` is a tool result that holds `id` as a whole word.
fn holds(message: &ChatMessage, id: &str) -> bool {
    match message {
        ChatMessage::Tool { text, .. } => contains_word(text, id),
        _ => false,
    }
}

/// Whether `id` is in `text` with no letter, digit, `-` or `_` right
/// before or after it: « r1 » is not in « r12 », nor « 1 » in « 2026-12-01 ».
fn contains_word(text: &str, id: &str) -> bool {
    if id.trim().is_empty() {
        return false;
    }
    let part_of_word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(id).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + id.len()..].chars().next();
        !before.is_some_and(part_of_word) && !after.is_some_and(part_of_word)
    })
}

#[cfg(test)]
mod tests;
