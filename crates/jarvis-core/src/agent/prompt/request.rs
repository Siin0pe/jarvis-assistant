//! A request with its files, as the model reads it (ADR-0126).

use jarvis_protocol::{Lang, ToolContent, UserInput};

use super::messages::{input_text, text_part};
use super::numbers;

/// What the note on the files attached to a request starts with, whatever it
/// says next: how [`is_attached_paths`] knows it.
pub(super) const ATTACHED: &str = "\n\n[Jarvis: the user attached these files. ";

/// Before the paths of files nobody read yet. It names no tool: the core knows
/// no plugin, and each tool's description says what it reads.
pub(super) const UNREAD: &str = "Only their paths are here: read each one with the tool made \
for its type before answering about it. ";

/// Before the paths of the images that follow the note in the request.
const SHOWN: &str = "You see these images right after this note, in this order: ";

/// Before the paths of the files whose reading follows the request, done or
/// not: a refusal is told there too.
const READ: &str = "Jarvis just opened these: what each one holds, or why it could not be \
opened, is in the results below. ";

/// Before the paths of the images the model cannot see.
const UNSEEN: &str = "You cannot see these images, and Jarvis just told the user so: describe \
none of them, and do not say it again: ";

/// [`UNREAD`], after files that were read.
const OTHERS_UNREAD: &str = "Of these, only the paths are here: read each one with the tool made \
for its type before answering about it. ";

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

/// In place of the text of a request made of files alone: the user wrote
/// nothing, so neither the history nor the memory holds these words.
pub(super) const FILES_ALONE: &str = "[Jarvis: the user sent these files without a word: tell them briefly \
what the files hold.]";

/// What the user wrote, or [`FILES_ALONE`] for files sent without a word.
pub(in crate::agent) fn attached_request(input: &UserInput) -> &str {
    let text = input_text(input);
    if text.trim().is_empty() && input.attachments().is_some() {
        FILES_ALONE
    } else {
        text
    }
}

/// A request as the model reads it: what the user wrote in `lang`, each number
/// read one way ([`numbers::plain`]), then the paths of the files attached to
/// it, in a part of their own.
///
/// # Errors
///
/// The reason the paths cannot be written as JSON.
pub(in crate::agent) fn request_parts(
    input: &UserInput,
    lang: Lang,
) -> Result<Vec<ToolContent>, String> {
    let text = &*numbers::plain(attached_request(input), lang);
    let Some(files) = input.attachments() else {
        return Ok(vec![text_part(text)]);
    };
    let unread = OpenedFiles {
        unread: files.paths().iter().map(String::as_str).collect(),
        ..OpenedFiles::default()
    };
    Ok(vec![text_part(text), text_part(&unread.note()?)])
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

/// What became of a request's files before the model reads it, by path.
#[derive(Debug, Default)]
pub(in crate::agent) struct OpenedFiles<'a> {
    /// The images put in the request.
    pub(in crate::agent) shown: Vec<&'a str>,
    /// The files whose reading, done or refused, follows the request.
    pub(in crate::agent) read: Vec<&'a str>,
    /// The images nothing opens, or that the model could not see.
    pub(in crate::agent) unseen: Vec<&'a str>,
    /// The files no running tool says it opens.
    pub(in crate::agent) unread: Vec<&'a str>,
}

impl OpenedFiles<'_> {
    /// The note that tells the model where each file is.
    ///
    /// # Errors
    ///
    /// The reason the paths cannot be written as JSON.
    fn note(&self) -> Result<String, String> {
        let unread = if self.shown.is_empty() && self.read.is_empty() && self.unseen.is_empty() {
            UNREAD
        } else {
            OTHERS_UNREAD
        };
        let groups = [
            (SHOWN, &self.shown),
            (READ, &self.read),
            (UNSEEN, &self.unseen),
            (unread, &self.unread),
        ];
        let mut note = ATTACHED.to_owned();
        for (index, (says, paths)) in groups
            .into_iter()
            .filter(|(_, paths)| !paths.is_empty())
            .enumerate()
        {
            if index > 0 {
                note.push_str(". ");
            }
            note.push_str(says);
            // As JSON: a file's name is text from outside, and a quote or a
            // new line in it stays inside its string.
            note.push_str(&serde_json::to_string(paths).map_err(|err| err.to_string())?);
        }
        note.push(']');
        Ok(note)
    }

    /// Rewrites the note of `request`, the parts of the user's message, and
    /// puts `images` right after it, in the message that asks about them: the
    /// model denied an image it was given in a message of its own (ADR-0126).
    ///
    /// # Errors
    ///
    /// The reason the paths cannot be written as JSON.
    pub(in crate::agent) fn put_in(
        &self,
        request: &mut Vec<ToolContent>,
        images: Vec<ToolContent>,
    ) -> Result<(), String> {
        let note = text_part(&self.note()?);
        let at = request
            .iter()
            .position(|part| matches!(part, ToolContent::Text { text } if is_attached_paths(text)));
        let range = at.map_or(request.len()..request.len(), |at| at..at + 1);
        request.splice(range, std::iter::once(note).chain(images));
        Ok(())
    }
}

/// Whether `text` of a request is the paths of its files, or of those opened
/// before it. They came from outside with the files: what a name holds was not
/// given by the user.
pub(in crate::agent) fn is_attached_paths(text: &str) -> bool {
    text.starts_with(ATTACHED) || text.starts_with(OPENED)
}
