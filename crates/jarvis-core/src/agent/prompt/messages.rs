//! The messages of a conversation, built from text.

use jarvis_protocol::{ChatMessage, ToolContent, UserInput};

/// A request of the user, as text.
pub(super) fn user(text: &str) -> ChatMessage {
    ChatMessage::User(vec![text_part(text)])
}

/// A part of a message, as text.
pub(super) fn text_part(text: &str) -> ToolContent {
    ToolContent::Text {
        text: text.to_owned(),
    }
}

/// An answer that called no tool.
pub(super) fn assistant(text: &str) -> ChatMessage {
    ChatMessage::Assistant {
        text: text.to_owned(),
        tool_calls: Vec::new(),
    }
}

/// What the user asked, as text.
pub(crate) fn input_text(input: &UserInput) -> &str {
    match input {
        UserInput::Text { text }
        | UserInput::Voice { text, .. }
        | UserInput::Action { text, .. }
        | UserInput::Notice { text, .. } => text,
    }
}
