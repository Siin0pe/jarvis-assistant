//! What the user's request says, with the questions of Jarvis it answers.

use jarvis_protocol::{ChatMessage, ToolContent};

use crate::agent::prompt::is_attached_paths;

mod en;
mod fr;

/// The texts of the request, the newest first: the last message of the user,
/// and a question of Jarvis just before it with what it answers: « Demain à 9
/// heures ? », « Oui ». The question may stand anywhere in what Jarvis said
/// since: a sentence or a notice may follow it. An older request is left out:
/// its words are its own. So are the names of the files attached: « Recette 45
/// minutes.pdf » asks for no timer of 45 minutes.
pub(super) fn parts(messages: &[ChatMessage]) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    // Whether the message read is after the request, and whether a question
    // stands between it and the one before.
    let mut request = true;
    let mut question = true;
    for message in messages.iter().rev() {
        match message {
            ChatMessage::User(held) => {
                if !question {
                    break;
                }
                parts.extend(held.iter().filter_map(|part| match part {
                    ToolContent::Text { text } if !is_attached_paths(text) => {
                        Some(Part::Said(text))
                    }
                    ToolContent::Text { .. }
                    | ToolContent::Image { .. }
                    | ToolContent::ResourceLink { .. } => None,
                }));
                request = false;
                question = false;
            }
            // The answers of the turn itself come after its request.
            ChatMessage::Assistant { text, .. } if !request && text.contains('?') => {
                parts.push(Part::Asked(text));
                // What the question answers is read next.
                question = true;
            }
            ChatMessage::Assistant { .. }
            | ChatMessage::Tool { .. }
            | ChatMessage::System(_)
            | ChatMessage::Context(_) => {}
        }
    }
    parts
}

/// Whether `question` asks which timer the user means.
pub(super) fn asks_which(question: &str) -> bool {
    let question = question.to_lowercase();
    fr::ASKS_WHICH
        .iter()
        .chain(en::ASKS_WHICH)
        .any(|asked| question.contains(asked))
}

/// A text of the request.
#[derive(Debug, Clone, Copy)]
pub(super) enum Part<'a> {
    /// By the user.
    Said(&'a str),
    /// By Jarvis, as a question.
    Asked(&'a str),
}

/// Whether a text of the request holds what is looked for, `said` by the user
/// or `asked` by Jarvis.
pub(super) fn says(
    messages: &[ChatMessage],
    said: impl Fn(&str) -> bool,
    asked: impl Fn(&str) -> bool,
) -> bool {
    parts(messages).into_iter().any(|part| match part {
        Part::Said(text) => said(text),
        Part::Asked(text) => asked(text),
    })
}
