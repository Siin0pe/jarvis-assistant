//! What the user's request says, with the questions of Jarvis it answers.

use jarvis_protocol::{ChatMessage, ToolContent};

/// Whether a text of the request, the last message of the user, holds what is
/// looked for, `said` by the user. A question of Jarvis just before it counts
/// when it is `asked` there, with what it answers: « Demain à 9 heures ? »,
/// « Oui ». It may stand anywhere in what Jarvis said since: a sentence or a
/// notice may follow it. An older request does not: its words are its own.
pub(super) fn says(
    messages: &[ChatMessage],
    said: impl Fn(&str) -> bool,
    asked: impl Fn(&str) -> bool,
) -> bool {
    // Whether the message read is after the request, and whether a question
    // stands between it and the one before.
    let mut request = true;
    let mut question = true;
    for message in messages.iter().rev() {
        match message {
            ChatMessage::User(parts) => {
                if !question {
                    return false;
                }
                let held = parts.iter().any(|part| match part {
                    ToolContent::Text { text } => said(text),
                    ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
                });
                if held {
                    return true;
                }
                request = false;
                question = false;
            }
            // The answers of the turn itself come after its request.
            ChatMessage::Assistant { text, .. } if !request => {
                if text.contains('?') {
                    if asked(text) {
                        return true;
                    }
                    // What the question answers is read next.
                    question = true;
                }
            }
            ChatMessage::Assistant { .. } | ChatMessage::Tool { .. } | ChatMessage::System(_) => {}
        }
    }
    false
}
