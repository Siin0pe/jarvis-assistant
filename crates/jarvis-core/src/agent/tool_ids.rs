//! An identifier the model passes must come from a tool: a call that names
//! a reminder to cancel by an id no tool result of the turn holds is not
//! run, so an id the model made up never reaches the plugin (ADR-0112).
//! The names of the objects those ids stand for come from the plugins'
//! typed `_meta["jarvis/names"]`, never from the text of a result.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use jarvis_protocol::{ChatMessage, PluginId, ToolCall, ToolCallId};
use serde_json::Value;

use super::earlier_ids;
use super::ports::PlanGate;

/// The names plugins gave their objects in this turn, by plugin and id
/// (`_meta["jarvis/names"]`, ADR-0112). Two names that differ leave the
/// object unnamed.
#[derive(Debug, Default)]
pub(super) struct Names {
    entries: HashMap<PluginId, HashMap<String, Option<String>>>,
}

impl Names {
    /// Keeps `name` for `id` of `plugin`; two names that differ leave no
    /// name.
    pub(super) fn record(&mut self, plugin: &PluginId, id: String, name: String) {
        let by_id = self.entries.entry(plugin.clone()).or_default();
        match by_id.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(Some(name));
            }
            Entry::Occupied(mut entry) => {
                if entry.get().as_deref() != Some(name.as_str()) {
                    entry.insert(None);
                }
            }
        }
    }

    /// The one name kept for `id` of `plugin`, if any.
    pub(super) fn get(&self, plugin: &PluginId, id: &str) -> Option<&str> {
        self.entries.get(plugin)?.get(id)?.as_deref()
    }
}

/// `call` when every argument `gate` says is an id (`PlanGate::ids`)
/// appeared in a tool result of `messages`, else why not, for the model to
/// read.
pub(super) fn checked(
    gate: &dyn PlanGate,
    call: ToolCall,
    messages: &[ChatMessage],
) -> Result<ToolCall, String> {
    let pointers = gate.ids(&call);
    let looks_up = gate.looks_up(&call);
    by_pointers(call, &pointers, looks_up, messages)
}

/// `call` when every argument at `pointers` appeared in a tool result of
/// `messages`, else why not; an id of an earlier request serves only a call
/// that `looks_up` (ADR-0179). An argument left out is the tool's to refuse.
fn by_pointers(
    call: ToolCall,
    pointers: &[String],
    looks_up: bool,
    messages: &[ChatMessage],
) -> Result<ToolCall, String> {
    for pointer in pointers {
        let id = match call.arguments.pointer(pointer) {
            None => continue,
            Some(Value::String(id)) => id.clone(),
            Some(other) => other.to_string(),
        };
        if !messages.iter().any(|message| holds(message, &id, looks_up)) {
            // Never the id itself: the model reads this among the tool
            // results, and the same call would find it there.
            return Err(format!(
                "the id at {pointer} of {} is in no tool result of this request: call the \
                 tool that lists them first (tools.load gives it when it is not offered), then \
                 use an id it gave",
                call.tool
            ));
        }
    }
    Ok(call)
}

/// For each of `calls` that names an object by an id, the object's name
/// its plugin gave in this turn, for the card to say.
pub(super) fn names(
    gate: &dyn PlanGate,
    calls: &[ToolCall],
    names: &Names,
) -> HashMap<ToolCallId, String> {
    calls
        .iter()
        .filter_map(|call| {
            let name = name_by_pointers(call, &gate.ids(call), names)?;
            Some((call.id.clone(), name.to_owned()))
        })
        .collect()
}

/// The name of the one object `call` names by an id: the one its plugin
/// gave in this turn. `None` when no name was given, or two names differ: a
/// card never shows a name it is not sure of.
fn name_by_pointers<'n>(call: &ToolCall, pointers: &[String], names: &'n Names) -> Option<&'n str> {
    let [pointer] = pointers else { return None };
    let id = call.arguments.pointer(pointer)?.as_str()?;
    names.get(&call.plugin_id, id)
}

/// Whether `message` is a tool result that holds `id` as a whole word, one of
/// an earlier request counting only when `earlier`.
fn holds(message: &ChatMessage, id: &str, earlier: bool) -> bool {
    match message {
        ChatMessage::Tool { text, .. } => {
            (earlier || !earlier_ids::are_in(text)) && contains_word(text, id)
        }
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
