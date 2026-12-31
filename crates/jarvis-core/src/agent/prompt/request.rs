//! A request with its files, as the model reads it (ADR-0126).

use jarvis_protocol::{ChatMessage, ToolContent, UserInput};
use serde_json::json;

use super::super::attached::extension;
use super::messages::{input_text, text_part};

/// What the list of the files attached to a request starts with: how
/// [`is_attached_paths`] knows it.
pub(super) const ATTACHED: &str = "\n\n[Jarvis: the user attached these files: ";

/// What heads the images that tools returned: a tool message carries text only,
/// so they follow in a message of the user's, which is no request of theirs.
const TOOL_IMAGES: &str = "Images returned by the tools above:";

/// What the note on the files opened by an earlier request starts with.
const OPENED: &str = "\n\n[Jarvis: files opened earlier: ";

/// Ends that note, after the paths. Beside the request, because such words
/// beside the past one, or in place of its result, changed little (3 of 24
/// opened again, against 19 of 20 here with the first words, Qwen3.5-9B). It
/// never says that the model no longer sees them: after « merci », it told the
/// user so instead of opening the image (opened 5 of 9 times, against 8 of 8
/// with these words).
const AGAIN: &str = ". Their content is not kept. If this request asks anything about one, even a \
detail, call the tool that reads it, then answer. Never say that you cannot see it: open it.]";

/// A request as the model reads it: what the user wrote, then the name and the
/// type of each file attached to it, in a part of their own. Files sent alone
/// are that part alone.
///
/// # Errors
///
/// The reason the list cannot be written as JSON.
pub(in crate::agent) fn request_parts(input: &UserInput) -> Result<Vec<ToolContent>, String> {
    let text = input_text(input);
    let Some(files) = input.attachments() else {
        return Ok(vec![text_part(text)]);
    };
    let listed: Vec<_> = files
        .paths()
        .iter()
        .map(|path| json!({ "path": path, "type": extension(path).map(str::to_ascii_lowercase) }))
        .collect();
    // As JSON: a file's name is text from outside, and a quote or a new line
    // in it stays inside its string.
    let listed = serde_json::to_string(&listed).map_err(|err| err.to_string())?;
    let note = text_part(&[ATTACHED, &listed, "]"].concat());
    Ok(if text.trim().is_empty() {
        vec![note]
    } else {
        vec![text_part(text), note]
    })
}

/// The note that has the files at `paths`, opened by an earlier request, opened
/// again for this one.
///
/// # Errors
///
/// The reason the paths cannot be written as JSON.
pub(in crate::agent) fn opened_earlier_note(paths: &[String]) -> Result<ToolContent, String> {
    // As JSON: a file's name is text from outside.
    let paths = serde_json::to_string(paths).map_err(|err| err.to_string())?;
    Ok(text_part(&[OPENED, &paths, AGAIN].concat()))
}

/// Whether `text` of a request is the paths of its files, or of those opened
/// before it. They came from outside with the files: what a name holds was not
/// given by the user.
pub(in crate::agent) fn is_attached_paths(text: &str) -> bool {
    text.starts_with(ATTACHED) || text.starts_with(OPENED)
}

/// The message that gives the model `images` that tools returned, if any.
pub(in crate::agent) fn tool_images(images: Vec<ToolContent>) -> Option<ChatMessage> {
    (!images.is_empty()).then(|| {
        let mut parts = vec![text_part(TOOL_IMAGES)];
        parts.extend(images);
        ChatMessage::User(parts)
    })
}

/// Whether `message` is a request of the user's, or a line given as one: not
/// the images of [`tool_images`].
pub(in crate::agent) fn is_request(message: &ChatMessage) -> bool {
    matches!(message, ChatMessage::User(parts)
        if !matches!(parts.first(), Some(ToolContent::Text { text }) if text == TOOL_IMAGES))
}
