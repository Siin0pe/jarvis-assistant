//! What a server's error means for the user, when its own words mislead the
//! model: a leaf the session and the servers known in advance both read.

use jarvis_protocol::{ToolContent, ToolOutcome, ToolResult};

/// An error a server is known to answer, and what the user can do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownFailure {
    /// Words of the server's error that tell it from the others.
    pub says: &'static str,
    /// What the model reads after them.
    pub means: &'static str,
}

/// `result` with what its error means added, when it failed in a way
/// `known` lists. A tool that succeeded may quote the same words (a mail).
pub(crate) fn explained(mut result: ToolResult, known: &[KnownFailure]) -> ToolResult {
    if result.outcome != ToolOutcome::Failed {
        return result;
    }
    let meaning = known.iter().find(|failure| {
        result.content.iter().any(|content| match content {
            ToolContent::Text { text } => text.contains(failure.says),
            ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
        })
    });
    if let Some(failure) = meaning {
        result.content.push(ToolContent::Text {
            text: failure.means.to_owned(),
        });
    }
    result
}
