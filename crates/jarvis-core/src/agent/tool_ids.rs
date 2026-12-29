//! An identifier the model passes must come from a tool: a call that names
//! a reminder to cancel by an id no tool result of the turn holds is not
//! run, so an id the model made up never reaches the plugin (ADR-0112).
//! An id replayed from an earlier turn of an online account serves lookups
//! only (ADR-0180); one replayed from a built-in plugin's `{id: name}` map
//! also allows a change, which then forces a confirmation card naming the
//! object (ADR-0184). The names of the objects those ids stand for come from
//! the plugins' typed `_meta["jarvis/names"]`, never from the text of a
//! result.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, ChatMessage, PluginId, ToolCall, ToolCallId};
use serde_json::Value;

use super::earlier_ids::{self, ReplayedNames};
use super::ports::PlanGate;

/// The names plugins gave their objects, by plugin and id
/// (`_meta["jarvis/names"]`, ADR-0112, ADR-0184). Within the current turn, two
/// names that differ leave the object unnamed; for earlier turns, only the
/// latest replayed name is kept and the current turn always takes precedence.
#[derive(Debug, Default)]
pub(super) struct Names {
    entries: HashMap<PluginId, HashMap<String, Option<String>>>,
    earlier: ReplayedNames,
}

impl Names {
    /// Sets the latest names replayed from earlier turns.
    pub(super) fn set_earlier(&mut self, earlier: ReplayedNames) {
        self.earlier = earlier;
    }

    /// Keeps `name` for `id` of `plugin` in the current turn; two names that
    /// differ leave no name.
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

    /// The one name kept for `id` of `plugin`, if any: the current turn's
    /// entry first (including a conflict as `None`), else the latest replayed
    /// name from earlier turns.
    pub(super) fn get(&self, plugin: &PluginId, id: &str) -> Option<&str> {
        if let Some(current) = self.entries.get(plugin).and_then(|by_id| by_id.get(id)) {
            return current.as_deref();
        }
        self.earlier.get(plugin, id)
    }
}

/// A call whose identifiers passed the guard, with whether a modification
/// relies on an identifier read only in an earlier request (ADR-0184).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CheckedCall {
    pub(super) call: ToolCall,
    pub(super) from_earlier: bool,
}

/// `call` when every argument `gate` says is an id (`PlanGate::ids`)
/// appeared in a tool result of `messages`, else why not, for the model to
/// read.
pub(super) fn checked(
    gate: &dyn PlanGate,
    call: ToolCall,
    messages: &[ChatMessage],
) -> Result<CheckedCall, String> {
    let pointers = gate.ids(&call);
    let looks_up = gate.looks_up(&call);
    by_pointers(call, &pointers, looks_up, messages)
}

/// `call` when every argument at `pointers` appeared in a tool result of
/// `messages`, else why not; an online account's earlier id serves only a call
/// that `looks_up` (ADR-0180), while a built-in plugin's replayed `{id: name}`
/// key also allows a change, marked `from_earlier` so the gate forces a card
/// (ADR-0184). An id also read in the current turn is not marked earlier. An
/// argument left out is the tool's to refuse.
fn by_pointers(
    call: ToolCall,
    pointers: &[String],
    looks_up: bool,
    messages: &[ChatMessage],
) -> Result<CheckedCall, String> {
    let online = call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX);
    let mut from_earlier = false;
    for pointer in pointers {
        let id = match call.arguments.pointer(pointer) {
            None => continue,
            Some(Value::String(id)) => id.clone(),
            Some(other) => other.to_string(),
        };
        if messages.iter().any(|message| holds_current(message, &id)) {
            continue;
        }
        if messages
            .iter()
            .any(|message| holds_earlier(message, &id, looks_up, online))
        {
            if !looks_up {
                from_earlier = true;
            }
            continue;
        }
        // Never the id itself: the model reads this among the tool
        // results, and the same call would find it there.
        return Err(format!(
            "the id at {pointer} of {} is in no tool result of this request: call the \
             tool that lists them first (tools.load gives it when it is not offered), then \
             use an id it gave",
            call.tool
        ));
    }
    Ok(CheckedCall { call, from_earlier })
}

/// For each of `calls` that names an object by an id, the object's name
/// its plugin gave, for the card to say.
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
/// gave. `None` when no name was given, or two names of the current turn
/// differ: a card never shows a name it is not sure of.
fn name_by_pointers<'n>(call: &ToolCall, pointers: &[String], names: &'n Names) -> Option<&'n str> {
    let [pointer] = pointers else { return None };
    let id = call.arguments.pointer(pointer)?.as_str()?;
    names.get(&call.plugin_id, id)
}

/// Whether `message` is a current-turn tool result that holds `id` as a whole
/// word (neither an ADR-0180 online replay nor an ADR-0184 plugin replay).
fn holds_current(message: &ChatMessage, id: &str) -> bool {
    match message {
        ChatMessage::Tool { text, .. } => {
            !earlier_ids::are_in(text)
                && !earlier_ids::are_named_in(text)
                && contains_word(text, id)
        }
        _ => false,
    }
}

/// Whether `message` is a replayed earlier-turn tool result holding `id`:
/// - built-in plugin `{id: name}` replay: exact JSON key match only (never
///   matching free-text names or online account calls, ADR-0184);
/// - online account id replay: whole-word match, only when `looks_up`
///   (ADR-0180).
fn holds_earlier(message: &ChatMessage, id: &str, looks_up: bool, online: bool) -> bool {
    match message {
        ChatMessage::Tool { text, .. } => {
            (!online && earlier_ids::has_named_id(text, id))
                || (looks_up && earlier_ids::are_in(text) && contains_word(text, id))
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
