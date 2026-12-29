//! A past turn as the model reads it: the request, the tools that did it,
//! then the answer.
//!
//! With the answer alone (« Le rappel est bien programmé »), the model copied
//! the sentence for the next request and called nothing (JAR-523).

use jarvis_protocol::{
    ChatMessage, CoreToolName, RequestedToolCall, ToolCall, ToolOutcome, Turn, UserInput,
};

use super::messages::assistant;
use super::request::request_parts;

/// What a past call answered, as the model reads it: never what the tool
/// gave, which is out of date, may be long, and would let an id or an
/// address of an earlier turn pass for one read now (`tool_ids.rs`, `given.rs`).
pub(super) const RAN: &str = "Done.";

/// The longest arguments of a past call given again, in bytes of JSON
/// (`docs/rules/numbers.md`): those of a document written are read again at
/// every later request.
pub(super) const MAX_ARGUMENTS: usize = 1_000;

/// Pushes `turn` into the conversation. A notice was said by Jarvis itself:
/// it is an answer alone. The files attached to a request stay with it: the
/// next one may go on about them.
///
/// # Errors
///
/// See [`request_parts`].
pub(super) fn push(messages: &mut Vec<ChatMessage>, turn: &Turn) -> Result<(), String> {
    match &turn.input {
        UserInput::Notice { text, .. } => messages.push(assistant(text)),
        input @ (UserInput::Text { .. } | UserInput::Voice { .. } | UserInput::Action { .. }) => {
            messages.push(ChatMessage::User(request_parts(input, turn.lang)?));
            push_calls(messages, turn);
            if !turn.output.is_empty() {
                messages.push(assistant(&turn.output));
            }
        }
    }
    Ok(())
}

/// Pushes the calls of `turn` that ran, as one plan, each with [`RAN`].
fn push_calls(messages: &mut Vec<ChatMessage>, turn: &Turn) {
    let tool_calls: Vec<_> = turn
        .tool_calls
        .iter()
        .filter(|call| ran(call, turn))
        .filter_map(given_again)
        .collect();
    if tool_calls.is_empty() {
        return;
    }
    let results: Vec<_> = tool_calls
        .iter()
        .map(|call| ChatMessage::Tool {
            call_id: call.id.clone(),
            text: RAN.to_owned(),
        })
        .collect();
    messages.push(ChatMessage::Assistant {
        text: String::new(),
        tool_calls,
    });
    messages.extend(results);
}

/// Whether `call` did what it asked. One refused or failed is told by the
/// answer.
pub(in crate::agent) fn ran(call: &ToolCall, turn: &Turn) -> bool {
    turn.tool_results
        .iter()
        .any(|result| result.call_id == call.id && result.outcome == ToolOutcome::Done)
}

/// `call` as the model wrote it, unless its arguments are too long or it
/// only loaded a text that is no longer in the conversation.
fn given_again(call: &ToolCall) -> Option<RequestedToolCall> {
    let arguments = call.arguments.to_string();
    let loads = [CoreToolName::LoadSkill, CoreToolName::ToolsLoad]
        .iter()
        .any(|loader| loader.as_str() == call.tool);
    (!loads && arguments.len() <= MAX_ARGUMENTS).then(|| RequestedToolCall {
        id: call.id.as_str().to_owned(),
        name: call.tool.clone(),
        arguments,
    })
}
