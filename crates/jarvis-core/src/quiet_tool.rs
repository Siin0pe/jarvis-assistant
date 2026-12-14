//! The core tools that quiet Jarvis when the user asks it in their own
//! words: `listen.pause` does what the direct command « pause » does
//! (EF-26), `turn.stop` what « stop » does (EF-05).
//!
//! A direct command only knows a phrase said alone, so « mets-toi en
//! pause s'il te plaît » or « arrête de parler, Jarvis » goes to the model,
//! which calls one of these. Each ends the turn: the model is not asked
//! again. The turn's relay pauses listening (`ListenController::pause`, the
//! direct command's path) or cuts the voice when it sees the call; the loop
//! then says the pause's ready-made phrase, or ends the turn interrupted,
//! with nothing more said.
//!
//! A leaf: the agent loop, the permission gate and the orchestrator name it.

use jarvis_protocol::{CORE_PLUGIN, CoreToolName, Lang, ToolCall, ToolSpec};
use serde::Deserialize;
use serde_json::json;

/// Name of the core tool that pauses listening.
pub(crate) const LISTEN_PAUSE: &str = CoreToolName::ListenPause.as_str();

/// Name of the core tool that stops the answer.
pub(crate) const TURN_STOP: &str = CoreToolName::TurnStop.as_str();

/// What the model reads back once listening is paused.
pub(crate) const PAUSED: &str = "Listening is paused: the user wakes you with « Jarvis ».";

/// What the model reads back once the answer is stopped.
pub(crate) const STOPPED: &str = "Stopped: say nothing more.";

/// How a call of these tools ends the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quiet {
    /// Listening is paused, and the pause's phrase ends the answer.
    Pause,
    /// The voice is cut, and the turn ends interrupted.
    Stop,
}

/// The arguments of both tools: none, parsed strictly, as the model's
/// output is untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

/// An object with no property, for both schemas.
fn no_arguments() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false,
    })
}

/// The tools as the model sees them.
pub(crate) fn specs() -> [ToolSpec; 2] {
    [
        ToolSpec {
            name: LISTEN_PAUSE.to_owned(),
            description: "Pause yourself until the user says « Jarvis » again. Call it when asked, in any words, to pause, to stop listening or to leave them alone. « Pause » with no reminder or timer named is for you.".to_owned(),
            input_schema: no_arguments(),
        },
        ToolSpec {
            name: TURN_STOP.to_owned(),
            description: "Stop talking now, in silence. Call it when asked, in any words, to stop talking or to be quiet.".to_owned(),
            input_schema: no_arguments(),
        },
    ]
}

/// How `call` ends the turn, `None` for any other tool than these two of
/// the core.
pub(crate) fn quiet(call: &ToolCall) -> Option<Quiet> {
    if call.plugin_id.as_str() != CORE_PLUGIN {
        return None;
    }
    match call.tool.as_str() {
        LISTEN_PAUSE => Some(Quiet::Pause),
        TURN_STOP => Some(Quiet::Stop),
        _ => None,
    }
}

/// What the model reads back for `quiet`.
pub(crate) fn result(quiet: Quiet) -> &'static str {
    match quiet {
        Quiet::Pause => PAUSED,
        Quiet::Stop => STOPPED,
    }
}

/// The phrase that confirms a pause, in `lang`: the same for the direct
/// command and the tool.
pub(crate) fn paused_text(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Je me mets en pause.",
        Lang::En => "Pausing.",
    }
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read: an argument the tool does not take.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if quiet(call).is_none() {
        return Ok(());
    }
    // serde reads an empty struct from `[]` too: the arguments are an object.
    if !call.arguments.is_object() {
        return Err(format!("{} takes an empty object", call.tool));
    }
    NoArgs::deserialize(&call.arguments)
        .map(drop)
        .map_err(|err| format!("{} takes no argument: {err}", call.tool))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use serde_json::Value;

    use super::*;

    fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    #[test]
    fn each_tool_says_how_it_ends_the_turn() {
        assert_eq!(quiet(&call(LISTEN_PAUSE, json!({}))), Some(Quiet::Pause));
        assert_eq!(quiet(&call(TURN_STOP, json!({}))), Some(Quiet::Stop));
        assert_eq!(quiet(&call("ui.show", json!({}))), None);
    }

    #[test]
    fn takes_no_argument() {
        for tool in [LISTEN_PAUSE, TURN_STOP] {
            assert_eq!(check(&call(tool, json!({}))), Ok(()), "{tool}");
            for arguments in [json!({ "for": "10 min" }), json!([]), json!("now")] {
                assert!(
                    check(&call(tool, arguments.clone())).is_err(),
                    "{tool} {arguments}"
                );
            }
        }
    }

    #[test]
    fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
        let mut other = call(LISTEN_PAUSE, json!({ "reminder": "r1" }));
        other.plugin_id = PluginId::new("jarvis.reminders");
        assert_eq!(quiet(&other), None);
        assert_eq!(check(&other), Ok(()));
    }

    #[test]
    fn the_pause_tool_says_a_bare_pause_is_for_jarvis() {
        let [pause, stop] = specs();
        assert!(
            pause
                .description
                .contains("« Pause » with no reminder or timer named is for you."),
            "{}",
            pause.description
        );
        assert!(
            stop.description.contains("stop talking"),
            "{}",
            stop.description
        );
    }
}
