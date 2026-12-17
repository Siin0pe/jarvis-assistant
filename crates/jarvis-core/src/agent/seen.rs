//! An identifier the model passes must come from a tool: a call that names
//! a reminder to cancel by an id no tool result of the turn holds is not
//! run, so an id the model made up never reaches the plugin (ADR-0112).

use jarvis_protocol::{ChatMessage, ToolCall};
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
