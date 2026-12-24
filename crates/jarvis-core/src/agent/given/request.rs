//! What the user's request says, with the questions of Jarvis it answers.

use jarvis_protocol::{ChatMessage, ToolContent};

/// Whether a text of the request, the last message of the user, holds what is
/// looked for, `said` by the user. A question of Jarvis just before it counts
/// when it is `asked` there, with what it answers: « Demain à 9 heures ? »,
/// « Oui ». An older request does not: its words are its own.
pub(super) fn says(
    messages: &[ChatMessage],
    said: impl Fn(&str) -> bool,
    asked: impl Fn(&str) -> bool,
) -> bool {
    let mut request = true;
    for message in messages.iter().rev() {
        match message {
            ChatMessage::User(parts) => {
                let held = parts.iter().any(|part| match part {
                    ToolContent::Text { text } => said(text),
                    ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
                });
                if held {
                    return true;
                }
                request = false;
            }
            // The answers of the turn itself come after its request.
            ChatMessage::Assistant { text, .. } if !request => {
                if !text.trim_end().ends_with('?') {
                    return false;
                }
                if asked(text) {
                    return true;
                }
                // What the question answers is read next.
                request = true;
            }
            ChatMessage::Assistant { .. } | ChatMessage::Tool { .. } | ChatMessage::System(_) => {}
        }
    }
    false
}
