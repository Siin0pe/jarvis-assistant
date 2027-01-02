//! A past turn as the model reads it: the request, the tools that did it,
//! then the answer.
//!
//! With the answer alone (« Le rappel est bien programmé »), the model copied
//! the sentence for the next request and called nothing (JAR-523).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, ChatMessage, CoreToolName, RequestedToolCall, ToolCall, ToolCallId,
    ToolContent, ToolOutcome, Turn, UserInput,
};

use super::super::earlier_ids::{self, ReplayedNames};
use super::messages::assistant;
use super::request::request_parts;

/// What a past call answered, as the model reads it: never what the tool
/// gave, which is out of date, may be long, and would let an id or an
/// address of an earlier turn pass for one read now (`tool_ids.rs`, `given.rs`).
/// An online account's result keeps its ids alone, to read again (ADR-0239),
/// and a built-in plugin's trusted result keeps its `{id: name}` pairs
/// (ADR-0239).
pub(super) const RAN: &str = "Done.";

/// What a past call that only read answered: its result is not in the
/// conversation. With [`RAN`] the model took the reading for an empty one, and
/// said it could not see the file instead of reading it again.
pub(super) const READ: &str = r#"{"ran":true,"result":"not kept"}"#;

/// The longest arguments of a past call given again, and the longest ids or
/// `{id: name}` pairs it gave, in bytes of JSON
/// (`docs/rules/numbers.md`): those of a document written are read again at
/// every later request.
pub(crate) const MAX_ARGUMENTS: usize = 1_000;

/// Pushes `turn` into the conversation. A notice was said by Jarvis itself:
/// it is an answer alone. The files attached to a request stay with it: the
/// next one may go on about them. Any `{id: name}` pairs replayed for a
/// built-in plugin are recorded into `replayed` in chronological order so the
/// card reads the latest replayed name per id.
///
/// # Errors
///
/// See [`request_parts`].
pub(super) fn push(
    messages: &mut Vec<ChatMessage>,
    turn: &Turn,
    call_names: &HashMap<ToolCallId, Arc<BTreeMap<String, String>>>,
    replayed: &mut ReplayedNames,
) -> Result<(), String> {
    match &turn.input {
        UserInput::Notice { text, .. } => messages.push(assistant(text)),
        input @ (UserInput::Text { .. } | UserInput::Voice { .. } | UserInput::Action { .. }) => {
            messages.push(ChatMessage::User(request_parts(input)?));
            push_calls(messages, turn, call_names, replayed);
            if !turn.output.is_empty() {
                messages.push(assistant(&turn.output));
            }
        }
    }
    Ok(())
}

/// Pushes the calls of `turn` that ran, each with [`answered`]: as one plan, but
/// for `tools.load`, a step of its own before the calls it made possible.
/// Without it, the model read that a deferred tool is called at once, and,
/// that tool not being in the request, took one whose name begins alike
/// (`listen.pause` for `list_…`).
fn push_calls(
    messages: &mut Vec<ChatMessage>,
    turn: &Turn,
    call_names: &HashMap<ToolCallId, Arc<BTreeMap<String, String>>>,
    replayed: &mut ReplayedNames,
) {
    let ran: Vec<_> = turn
        .tool_calls
        .iter()
        .filter(|call| ran(call, turn))
        .filter_map(|call| {
            let requested = given_again(call)?;
            let text = answered(call, turn, call_names, replayed);
            Some((requested, text))
        })
        .collect();
    let mut ran = ran.into_iter().peekable();
    while let Some(loads) = ran.peek().map(|(call, _)| loads_tools(&call.name)) {
        let (tool_calls, answers): (Vec<_>, Vec<_>) =
            std::iter::from_fn(|| ran.next_if(|(call, _)| loads_tools(&call.name) == loads))
                .map(|(call, text)| {
                    // A copy: the call and its answer both own the id.
                    let call_id = call.id.clone();
                    (call, ChatMessage::Tool { call_id, text })
                })
                .unzip();
        messages.push(ChatMessage::Assistant {
            text: String::new(),
            tool_calls,
        });
        messages.extend(answers);
    }
}

/// What `call` answered, as the model reads it again: the ids an online
/// account gave (ADR-0239), the `{id: name}` pairs a built-in plugin's trusted
/// call gave (ADR-0239), else [`READ`] for a call that only read, [`RAN`] for
/// any other.
fn answered(
    call: &ToolCall,
    turn: &Turn,
    call_names: &HashMap<ToolCallId, Arc<BTreeMap<String, String>>>,
    replayed: &mut ReplayedNames,
) -> String {
    let online = call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX);
    if online {
        return turn
            .tool_results
            .iter()
            .filter(|result| result.call_id == call.id)
            .flat_map(|result| &result.content)
            .find_map(|content| match content {
                ToolContent::Text { text } => earlier_ids::given(text, MAX_ARGUMENTS),
                _ => None,
            })
            .unwrap_or_else(|| RAN.to_owned());
    }
    if let Some(names) = call_names.get(&call.id)
        && let Some((text, kept)) = earlier_ids::given_named(names, MAX_ARGUMENTS)
    {
        for (id, name) in kept {
            replayed.record(&call.plugin_id, id, name);
        }
        return text;
    }
    if only_read(call, turn) { READ } else { RAN }.to_owned()
}

/// Whether `call`, of a built-in tool, changed nothing: a change has a receipt
/// (ADR-0239). `tools.load` gives no result to read again.
fn only_read(call: &ToolCall, turn: &Turn) -> bool {
    !loads_tools(&call.tool)
        && turn
            .tool_results
            .iter()
            .any(|result| result.call_id == call.id && result.receipt.is_none())
}

/// Whether the tool `name` puts others in the request.
fn loads_tools(name: &str) -> bool {
    name == CoreToolName::ToolsLoad.as_str()
}

/// Whether `call` did what it asked. One refused or failed is told by the
/// answer.
fn ran(call: &ToolCall, turn: &Turn) -> bool {
    turn.tool_results
        .iter()
        .any(|result| result.call_id == call.id && result.outcome == ToolOutcome::Done)
}

/// `call` as the model wrote it, unless its arguments are too long or it
/// only read a skill, whose text is no longer in the conversation.
fn given_again(call: &ToolCall) -> Option<RequestedToolCall> {
    let arguments = call.arguments.to_string();
    let skill = call.tool == CoreToolName::LoadSkill.as_str();
    (!skill && arguments.len() <= MAX_ARGUMENTS).then(|| RequestedToolCall {
        // Copies: the history keeps the turn.
        id: call.id.as_str().to_owned(),
        name: call.tool.clone(),
        arguments,
    })
}
