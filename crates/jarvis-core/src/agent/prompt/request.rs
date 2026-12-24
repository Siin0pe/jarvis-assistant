//! A request with its files, as the model reads it (ADR-0126).

use jarvis_protocol::{ToolContent, UserInput};

use super::messages::{input_text, text_part};

/// Before the paths of the files attached to a request. It names no tool: the
/// core knows no plugin, and each tool's description says what it reads.
pub(super) const ATTACHED: &str = "\n\n[Jarvis: the user attached these files. Only their paths are here: \
read each one with the tool made for its type before answering about it. ";

/// In place of the text of a request made of files alone: the user wrote
/// nothing, so neither the history nor the memory holds these words.
pub(super) const FILES_ALONE: &str = "[Jarvis: the user sent these files without a word: tell them briefly \
what the files hold.]";

/// A request as the model reads it: what the user wrote, then the paths of
/// the files attached to it, in a part of their own.
///
/// # Errors
///
/// The reason the paths cannot be written as JSON.
pub(in crate::agent) fn request_parts(input: &UserInput) -> Result<Vec<ToolContent>, String> {
    let text = input_text(input);
    let Some(files) = input.attachments() else {
        return Ok(vec![text_part(text)]);
    };
    let text = if text.trim().is_empty() {
        FILES_ALONE
    } else {
        text
    };
    // As JSON: a file's name is text from outside, and a quote or a new
    // line in it stays inside its string.
    let paths = serde_json::to_string(files).map_err(|err| err.to_string())?;
    Ok(vec![
        text_part(text),
        text_part(&format!("{ATTACHED}{paths}]")),
    ])
}

/// Whether `text` of a request is the paths of its files. They came from
/// outside with the files: what a name holds was not given by the user.
pub(in crate::agent) fn is_attached_paths(text: &str) -> bool {
    text.starts_with(ATTACHED)
}
