//! The messages of a conversation, built from text.

use jarvis_protocol::{ChatMessage, ToolContent, UserInput};

/// A part of a message, as text.
pub(super) fn text_part(text: &str) -> ToolContent {
    // A copy: most callers pass a literal or a text the history keeps.
    ToolContent::Text {
        text: text.to_owned(),
    }
}

/// An answer that called no tool.
pub(super) fn assistant(text: &str) -> ChatMessage {
    // A copy: the history keeps its text.
    ChatMessage::Assistant {
        text: text.to_owned(),
        tool_calls: Vec::new(),
    }
}

/// What the user asked, as text.
pub(crate) fn input_text(input: &UserInput) -> &str {
    match input {
        UserInput::Text { text, .. }
        | UserInput::Voice { text, .. }
        | UserInput::Action { text, .. }
        | UserInput::Notice { text, .. } => text,
    }
}
