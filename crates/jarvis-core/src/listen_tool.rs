//! The core tool `listen.pause` (JAR-297): « arrête de me répondre », said
//! in the user's own words, pauses listening as the direct command « pause »
//! does (EF-26). The conversation is kept, and the next request needs
//! « Jarvis ».
//!
//! A direct command only knows a phrase said alone, so a request to stop
//! worded freely went to the model, which had no way to do it, and the
//! follow-up window opened again after each answer. The model calls this
//! tool instead; the turn's relay pauses listening when it sees the call,
//! never cutting the turn: its answer is still said, and its end opens no
//! window, as listening is no longer active.
//!
//! A leaf: the agent loop, the permission gate and the orchestrator name it.

use jarvis_protocol::{CORE_PLUGIN, CoreToolName, ToolCall, ToolSpec};
use serde::Deserialize;
use serde_json::json;

/// Name of the core tool that pauses listening.
pub(crate) const LISTEN_PAUSE: &str = CoreToolName::ListenPause.as_str();

/// What the model reads back once listening is paused.
pub(crate) const PAUSED: &str = "Listening is paused once your answer ends: say a short goodbye. The user wakes you with « Jarvis ».";

/// The arguments of `listen.pause`: none, parsed strictly, as the model's
/// output is untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PauseArgs {}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: LISTEN_PAUSE.to_owned(),
        description: "Stop listening and answering until the user calls « Jarvis » again; the conversation is kept. Call it when the user asks you, in any words, to be quiet, to stop answering, to stop listening or to leave them alone.".to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false,
        }),
    }
}

/// Whether `call` is the core's `listen.pause`.
pub(crate) fn is_pause(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == LISTEN_PAUSE
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read: an argument it does not take.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if !is_pause(call) {
        return Ok(());
    }
    // serde reads an empty struct from `[]` too: the arguments are an object.
    if !call.arguments.is_object() {
        return Err("listen.pause takes an empty object".to_owned());
    }
    PauseArgs::deserialize(&call.arguments)
        .map(drop)
        .map_err(|err| format!("listen.pause takes no argument: {err}"))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use serde_json::Value;

    use super::*;

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: LISTEN_PAUSE.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    #[test]
    fn takes_no_argument() {
        assert_eq!(check(&call(json!({}))), Ok(()));
        for arguments in [json!({ "for": "10 min" }), json!([]), json!("now")] {
            assert!(check(&call(arguments.clone())).is_err(), "{arguments}");
        }
    }

    #[test]
    fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
        let mut other = call(json!({ "x": 1 }));
        other.plugin_id = PluginId::new("jarvis.files");
        assert!(!is_pause(&other));
        assert_eq!(check(&other), Ok(()));
    }
}
