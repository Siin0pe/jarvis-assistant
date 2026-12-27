//! The attached files a request may go on about once they are out of the
//! model's sight (ADR-0126). What a file holds is given for its own request
//! only (`prompt/past_turn.rs`); asked « et la couleur du fond ? » after, the
//! model answered from its last answer, and made the colour up.

use std::collections::HashMap;

use jarvis_protocol::{
    AttachedFiles, ChatMessage, PluginId, ToolCall, Turn, TurnContext, UserInput,
};

use super::super::attached::{extension, file_name, is_image};
use super::super::ports::PlanGate;
use super::super::prompt::{opened_earlier_note, ran};

/// How many exchanges before the request may have opened a file it goes on
/// about (proposed, `docs/rules/numbers.md`).
const EXCHANGES: usize = 3;

/// Adds to the request of `context`, the last of `messages`, that the files
/// opened lately are to be opened again. `owners`: the running tools, by name.
/// Nothing when it has files of its own.
///
/// # Errors
///
/// The reason the paths cannot be written as JSON.
pub(super) fn remind(
    gate: &dyn PlanGate,
    owners: &HashMap<String, PluginId>,
    context: &TurnContext,
    messages: &mut [ChatMessage],
) -> Result<(), String> {
    let speaks = match &context.turn.input {
        UserInput::Text { attachments, .. } => attachments.is_none(),
        UserInput::Voice { .. } => true,
        UserInput::Action { .. } | UserInput::Notice { .. } => false,
    };
    let mut paths = if speaks {
        opened(gate, owners, context)
    } else {
        Vec::new()
    };
    if context.profile.mmproj.is_none() {
        // The server refuses a request with an image it cannot read.
        paths.retain(|path| !is_image(path));
    }
    if let (false, Some(ChatMessage::User(request))) = (paths.is_empty(), messages.last_mut()) {
        request.push(opened_earlier_note(&paths)?);
    }
    Ok(())
}

/// The files the user attached that a call of the last [`EXCHANGES`] opened, or
/// was to open when a new request (« non, dis-moi juste la date ») or an error
/// cut its turn, the newest first. One deleted since stays: opening it again
/// fails and says so, where an answer from memory would not.
fn opened(
    gate: &dyn PlanGate,
    owners: &HashMap<String, PluginId>,
    context: &TurnContext,
) -> Vec<String> {
    let history = &context.history;
    let attached = |path: &str| {
        history
            .iter()
            .filter_map(|turn| turn.input.attachments())
            .flat_map(AttachedFiles::paths)
            .any(|given| same_name(given, path))
    };
    let mut found: Vec<String> = Vec::new();
    let exchanges = history
        .iter()
        .rev()
        .filter(|turn| !matches!(turn.input, UserInput::Notice { .. }));
    for turn in exchanges.take(EXCHANGES) {
        let turn: &Turn = turn;
        let mut asked = Vec::new();
        let mut unfinished = false;
        for call in &turn.tool_calls {
            let Some(path) = gate.reads_file(call) else {
                continue;
            };
            let cut = cut(call, turn);
            if (cut || ran(call, turn)) && attached(&path) {
                unfinished |= cut;
                if !found.contains(&path) {
                    found.push(path.clone());
                }
            }
            asked.push(path);
        }
        if !unfinished {
            continue;
        }
        // The core opens the files in order: those after the one cut were not
        // even asked for.
        let given = turn
            .input
            .attachments()
            .map_or(&[][..], AttachedFiles::paths);
        for path in given {
            if let Some(at) = asked.iter().position(|asked| same_name(path, asked)) {
                asked.swap_remove(at);
            } else if opens(gate, owners, path) && !found.contains(path) {
                found.push(path.clone());
            }
        }
    }
    found
}

/// Whether two paths name the same file, as far as their names tell: the gate
/// gives a call the real path of the file, which is another one behind a link
/// or on a network drive.
fn same_name(one: &str, other: &str) -> bool {
    file_name(one).eq_ignore_ascii_case(file_name(other))
}

/// Whether a running tool opens the kind of file of `path`.
fn opens(gate: &dyn PlanGate, owners: &HashMap<String, PluginId>, path: &str) -> bool {
    extension(path).is_some_and(|kind| {
        let kind = kind.to_ascii_lowercase();
        owners
            .iter()
            .any(|(tool, plugin)| gate.opens(plugin, tool, &kind).is_some())
    })
}

/// Whether `call` was under way when its turn ended: one refused or failed has
/// a result, and the core keeps none that comes after the end (ADR-0165).
fn cut(call: &ToolCall, turn: &Turn) -> bool {
    !turn
        .tool_results
        .iter()
        .any(|result| result.call_id == call.id)
}
