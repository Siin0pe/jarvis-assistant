//! The attached files a request may go on about once they are out of the
//! model's sight (ADR-0126). What a file holds is given for its own request
//! only (`past_turn.rs`); asked « et la couleur du fond ? » after, the model
//! answered from its last answer, and made the colour up.

use std::sync::Arc;

use jarvis_protocol::{AttachedFiles, ToolContent, Turn, UserInput};

use super::messages::text_part;
use super::past_turn::ran;

/// What the note starts with: how [`is_note`] knows it.
const OPENED: &str = "\n\n[Jarvis: you no longer see what these files, opened earlier, hold: ";

/// Ends the note, after the paths. Beside the request, because the same words
/// beside the past one, or in place of its result, changed little (3 of 24
/// opened again, against 19 of 20 here, Qwen3.5-9B).
const AGAIN: &str = ". If this request is about one, open it again first.]";

/// How many exchanges before the request may have opened a file it goes on
/// about (proposed).
const EXCHANGES: usize = 3;

/// The note for `request` after `history`; `None` when nothing attached was
/// opened lately, or when the request has files of its own.
///
/// # Errors
///
/// The reason the paths cannot be written as JSON.
pub(super) fn note(
    request: &UserInput,
    history: &[Arc<Turn>],
) -> Result<Option<ToolContent>, String> {
    let speaks = match request {
        UserInput::Text { attachments, .. } => attachments.is_none(),
        UserInput::Voice { .. } => true,
        UserInput::Action { .. } | UserInput::Notice { .. } => false,
    };
    let paths = if speaks { opened(history) } else { Vec::new() };
    if paths.is_empty() {
        return Ok(None);
    }
    // As JSON: a file's name is text from outside.
    let paths = serde_json::to_string(&paths).map_err(|err| err.to_string())?;
    Ok(Some(text_part(&[OPENED, &paths, AGAIN].concat())))
}

/// Whether `text` of a request is this note, which the user did not write.
pub(super) fn is_note(text: &str) -> bool {
    text.starts_with(OPENED)
}

/// The files attached in `history` that a call of the last [`EXCHANGES`]
/// opened, the newest first.
fn opened(history: &[Arc<Turn>]) -> Vec<&str> {
    let attached: Vec<&str> = history
        .iter()
        .filter_map(|turn| turn.input.attachments())
        .flat_map(AttachedFiles::paths)
        .map(String::as_str)
        .collect();
    let mut found = Vec::new();
    let exchanges = history
        .iter()
        .rev()
        .filter(|turn| !matches!(turn.input, UserInput::Notice { .. }));
    for turn in exchanges.take(EXCHANGES) {
        let given = turn
            .tool_calls
            .iter()
            .filter(|call| ran(call, turn))
            .filter_map(|call| call.arguments.as_object())
            .flat_map(|arguments| arguments.values())
            .filter_map(|value| value.as_str());
        for path in given {
            if attached.contains(&path) && !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found
}
