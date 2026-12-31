//! Between the model and the protocol: the model's tool calls become checked
//! protocol calls, and tool results become the text the model reads.

use std::borrow::Cow;
use std::collections::HashMap;

use jarvis_protocol::{
    PluginId, RequestedToolCall, ToolCall, ToolCallId, ToolContent, ToolResult, TurnId,
};
use jarvis_protocol::{ToolOutcome, link_line};
use serde_json::{Map, Value};

use super::ports::PlanGate;

use crate::mail_plugin;

/// Whether a mail plugin gives one of the tools of `owners` (tool name →
/// plugin), as `gate` knows them.
pub(crate) fn serves_mail(owners: &HashMap<String, PluginId>, gate: &dyn PlanGate) -> bool {
    let tools = owners.iter().map(|(tool, owner)| (owner, tool.as_str()));
    mail_plugin::serves(tools, |owner, tool| gate.mail(owner, tool))
}

/// Reads the model's tool calls during one turn, giving each a unique id.
#[derive(Debug)]
pub(crate) struct CallReader<'a> {
    owners: HashMap<String, PluginId>,
    turn_id: &'a TurnId,
    made: usize,
}

impl<'a> CallReader<'a> {
    /// A reader for the tools in `owners` (tool name → plugin).
    pub(crate) fn new(owners: HashMap<String, PluginId>, turn_id: &'a TurnId) -> Self {
        Self {
            owners,
            turn_id,
            made: 0,
        }
    }

    /// Replaces the known tool owners mid-turn (e.g. after `plugins.enable`
    /// registers a new plugin's tools) while keeping call numbering monotonic.
    pub(crate) fn set_owners(&mut self, owners: HashMap<String, PluginId>) {
        self.owners = owners;
    }

    /// Whether a mail plugin gives one of the turn's tools.
    pub(crate) fn serves_mail(&self, gate: &dyn PlanGate) -> bool {
        serves_mail(&self.owners, gate)
    }

    /// Turns one of the model's calls into a protocol call, or says what is
    /// wrong with it: an unknown tool, or arguments that are not a JSON
    /// object. The arguments stay a JSON value here: each tool parses them
    /// into its own struct (ADR-0007).
    pub(crate) fn read(&mut self, requested: &RequestedToolCall) -> Result<ToolCall, String> {
        let Some(plugin_id) = self.owners.get(&requested.name) else {
            return Err(format!("unknown tool {:?}", requested.name));
        };
        // Some models send "" for a tool without arguments.
        let raw = if requested.arguments.trim().is_empty() {
            "{}"
        } else {
            &requested.arguments
        };
        match serde_json::from_str::<Value>(raw) {
            Ok(arguments @ Value::Object(_)) => {
                let plugin_id = plugin_id.clone();
                Ok(self.numbered(plugin_id, requested.name.clone(), arguments))
            }
            Ok(_) => Err(format!(
                "arguments of {} are not a JSON object",
                requested.name
            )),
            Err(err) => Err(format!(
                "arguments of {} are not valid JSON: {err}",
                requested.name
            )),
        }
    }

    /// The turn's next call.
    fn numbered(&mut self, plugin_id: PluginId, tool: String, arguments: Value) -> ToolCall {
        self.made += 1;
        ToolCall {
            id: ToolCallId::new(format!("{}.{}", self.turn_id.as_str(), self.made)),
            plugin_id,
            tool,
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }
}

/// `call` as the next requests show it. The model server's template reads the
/// arguments as JSON: those that are no object become an empty one, and the
/// call's result says what was wrong with them.
pub(crate) fn for_history(mut call: RequestedToolCall) -> RequestedToolCall {
    if serde_json::from_str::<Map<String, Value>>(&call.arguments).is_err() {
        "{}".clone_into(&mut call.arguments);
    }
    call
}

/// A successful result made of one text.
pub(crate) fn text_result(call_id: &ToolCallId, text: String) -> ToolResult {
    ToolResult {
        call_id: call_id.clone(),
        content: vec![ToolContent::Text { text }],
        outcome: ToolOutcome::Done,
        undo: None,
        receipt: None,
        awaits: None,
        recorded: None,
        names: None,
    }
}

/// A failed result: timed out, bad arguments, no such tool.
pub(crate) fn error_result(call_id: &ToolCallId, message: &str) -> ToolResult {
    ToolResult {
        outcome: ToolOutcome::Failed,
        ..text_result(call_id, message.to_owned())
    }
}

/// The result of a call that never ran, refused for `reason`.
pub(crate) fn refused_result(call_id: &ToolCallId, reason: &str) -> ToolResult {
    ToolResult {
        outcome: ToolOutcome::Refused,
        ..text_result(call_id, format!("refused: {reason}"))
    }
}

/// Why a call did not run when the user said « non ».
pub(crate) const USER_REFUSED: &str = "the user refused";

/// What a failed or refused call asks of the answer (#358's wording): said
/// once, after the error, so the model reads it only when a call failed.
pub(crate) const FAILED: &str =
    "\nTell the user once what failed and what they can do, in a calm and even tone.";

/// The text the model reads for a result. Images go separately, after the
/// tool messages: chat tool messages carry text only.
pub(crate) fn result_text(result: &ToolResult) -> String {
    let mut out = String::new();
    let mut first = true;
    let mut has_image = false;
    for part in &result.content {
        let line = match part {
            ToolContent::Text { text } => Some(Cow::Borrowed(text.as_str())),
            ToolContent::Image { .. } => {
                has_image = true;
                None
            }
            ToolContent::ResourceLink {
                uri, name, title, ..
            } => Some(Cow::Owned(link_line(uri, name, title.as_deref()))),
        };
        let Some(line) = line else {
            continue;
        };
        if !first {
            out.push('\n');
        }
        out.push_str(&line);
        first = false;
    }
    // A refusal is an error to the model too: it did not happen. How to say
    // it comes with the error, read only when one happened: in the system
    // prompt, any rule on the form of the answer cost tool calls.
    if result.outcome != ToolOutcome::Done {
        out.insert_str(0, "Error: ");
        out.push_str(FAILED);
    }
    if has_image {
        out.push_str("\n(image attached below)");
    }
    out
}

#[cfg(test)]
mod tests;
