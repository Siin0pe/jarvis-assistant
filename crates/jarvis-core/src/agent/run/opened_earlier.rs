//! The attached files a request may go on about once they are out of the
//! model's sight (ADR-0126). What a file holds is given for its own request
//! only (`prompt/past_turn.rs`); asked « et la couleur du fond ? » after, the
//! model answered from its last answer, and made the colour up.

use jarvis_protocol::{
    AttachedFiles, ChatMessage, ToolCall, Turn, TurnContext, TurnStatus, UserInput,
};

use super::super::attached::{file_name, is_image};
use super::super::ports::PlanGate;
use super::super::prompt::{opened_earlier_note, ran};

/// How many exchanges before the request may have opened a file it goes on
/// about (proposed, `docs/rules/numbers.md`).
const EXCHANGES: usize = 3;

/// Adds to the request of `context`, the last of `messages`, that the files
/// opened lately are to be opened again. Nothing when it has files of its own.
///
/// # Errors
///
/// The reason the paths cannot be written as JSON.
pub(super) fn remind(
    gate: &dyn PlanGate,
    context: &TurnContext,
    messages: &mut [ChatMessage],
) -> Result<(), String> {
    let speaks = match &context.turn.input {
        UserInput::Text { attachments, .. } => attachments.is_none(),
        UserInput::Voice { .. } => true,
        UserInput::Action { .. } | UserInput::Notice { .. } => false,
    };
    let mut paths = if speaks {
        opened(gate, context)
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
/// was opening when a new request cut its turn (« non, dis-moi juste la
/// date »), the newest first. One deleted since stays: opening it again fails
/// and says so, where an answer from memory would not.
fn opened(gate: &dyn PlanGate, context: &TurnContext) -> Vec<String> {
    let history = &context.history;
    // By its name: the gate gives a call the real path of the file, which is
    // another one behind a link or on a network drive.
    let named = |path: &str, given: &String| file_name(given).eq_ignore_ascii_case(file_name(path));
    let attached = |path: &str| {
        history
            .iter()
            .filter_map(|turn| turn.input.attachments())
            .flat_map(AttachedFiles::paths)
            .any(|given| named(path, given))
    };
    let mut found: Vec<String> = Vec::new();
    let exchanges = history
        .iter()
        .rev()
        .filter(|turn| !matches!(turn.input, UserInput::Notice { .. }));
    for turn in exchanges.take(EXCHANGES) {
        let turn: &Turn = turn;
        let mut opened = Vec::new();
        let mut unfinished = false;
        for call in &turn.tool_calls {
            let cut = cut(call, turn);
            if let Some(path) = gate.reads_file(call)
                && (cut || ran(call, turn))
                && attached(&path)
            {
                unfinished |= cut;
                opened.push(path);
            }
        }
        // The files after the one cut were not even asked for.
        if let (true, Some(files)) = (unfinished, turn.input.attachments()) {
            let missing = |given: &&String| {
                let mut asked = turn
                    .tool_calls
                    .iter()
                    .filter_map(|call| gate.reads_file(call));
                !asked.any(|path| named(&path, given))
            };
            let rest = files.paths().iter().filter(missing);
            opened.extend(rest.cloned());
        }
        for path in opened {
            if !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found
}

/// Whether `call` was under way when its turn was interrupted: the core keeps
/// no result that comes after (ADR-0165).
fn cut(call: &ToolCall, turn: &Turn) -> bool {
    turn.status == TurnStatus::Interrupted
        && !turn
            .tool_results
            .iter()
            .any(|result| result.call_id == call.id)
}
