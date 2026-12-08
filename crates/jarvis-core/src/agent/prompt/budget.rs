//! The context budget of a request (JAR-201): how many estimated tokens one
//! request may carry, and how a conversation that outgrows it is cut.

use jarvis_protocol::{ChatMessage, ToolContent};

/// The profile's context size the budget is computed from (spec §6.3).
pub(crate) const CONTEXT_TOKENS: usize = 32_768;

/// The part of the context kept for the conversation, the rest left for the
/// answer (spec §6.3: the history is summarized past 24,000 of 32,768
/// tokens).
pub(crate) const PROMPT_TOKENS: usize = 24_000;

/// How many estimated tokens one request may carry: the profile's context
/// size scaled to the part the spec keeps for the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PromptBudget {
    tokens: usize,
}

impl PromptBudget {
    /// The budget of a context size: `ctxSize * 24,000 / 32,768`.
    pub(crate) fn of_ctx_size(ctx_size: u32) -> Self {
        let ctx = usize::try_from(ctx_size).unwrap_or(usize::MAX);
        Self {
            tokens: ctx.saturating_mul(PROMPT_TOKENS) / CONTEXT_TOKENS,
        }
    }

    /// The budget, in estimated tokens.
    pub(crate) fn tokens(self) -> usize {
        self.tokens
    }
}

/// The tokens a text is estimated to take: one per 3 bytes of UTF-8, the
/// estimate the system prompt's budget test uses (decided 2026-12-05,
/// JAR-116). A cautious estimate for prose, not a bound: digits, emoji or
/// non-Latin text can take more.
pub(crate) fn estimated_tokens(text: &str) -> usize {
    text.len().div_ceil(3)
}

/// The estimated tokens of one message.
pub(super) fn message_tokens(message: &ChatMessage) -> usize {
    match message {
        ChatMessage::System(text) | ChatMessage::Tool { text, .. } => estimated_tokens(text),
        ChatMessage::User(parts) => parts.iter().map(part_tokens).sum(),
        ChatMessage::Assistant { text, tool_calls } => {
            estimated_tokens(text)
                + tool_calls
                    .iter()
                    .map(|call| estimated_tokens(&call.name) + estimated_tokens(&call.arguments))
                    .sum::<usize>()
        }
    }
}

fn part_tokens(part: &ToolContent) -> usize {
    match part {
        ToolContent::Text { text } => estimated_tokens(text),
        ToolContent::Image { data, .. } => estimated_tokens(data),
    }
}

/// Tells the model that a tool result was cut to fit the context.
const TRUNCATED: &str = "\n[The result was truncated: it was too long to fit the context.]";

/// The conversation for one request, and the history it may have to give up
/// when the turn grows past the budget.
#[derive(Debug)]
pub(crate) struct Conversation {
    /// The system prompt, the newest history turns that fit, then the
    /// current request.
    pub(crate) messages: Vec<ChatMessage>,
    /// The number of messages of each history turn kept, oldest first:
    /// [`bound`] drops them whole.
    pub(crate) history_turns: Vec<usize>,
}

/// Keeps a request within `budget`: drops the oldest history turns, then
/// shortens its longest tool result, telling the model it was cut. The
/// system prompt and the current request are never removed, whatever their
/// size.
pub(crate) fn bound(
    messages: &mut Vec<ChatMessage>,
    history_turns: &mut Vec<usize>,
    budget: PromptBudget,
) {
    let budget = budget.tokens();
    while !history_turns.is_empty() && total_tokens(messages) > budget {
        let kept = history_turns.remove(0);
        messages.drain(1..1 + kept);
    }
    while total_tokens(messages) > budget {
        let Some(index) = longest_tool(messages) else {
            break;
        };
        let excess = total_tokens(messages) - budget;
        let ChatMessage::Tool { text, .. } = &mut messages[index] else {
            break;
        };
        if !truncate(text, excess) {
            break;
        }
    }
}

fn total_tokens(messages: &[ChatMessage]) -> usize {
    messages.iter().map(message_tokens).sum()
}

/// The index of the tool result with the most estimated tokens.
fn longest_tool(messages: &[ChatMessage]) -> Option<usize> {
    messages
        .iter()
        .enumerate()
        .filter(|(_, message)| matches!(message, ChatMessage::Tool { .. }))
        .max_by_key(|(_, message)| message_tokens(message))
        .map(|(index, _)| index)
}

/// Cuts about `excess` tokens' worth of `text` (3 bytes each), keeping whole
/// characters, and adds the truncation note. Returns `false` when nothing is
/// left to cut.
fn truncate(text: &mut String, excess: usize) -> bool {
    let body = match text.strip_suffix(TRUNCATED) {
        Some(body) => body,
        None => text.as_str(),
    };
    if body.is_empty() {
        return false;
    }
    // At least the marker's own length, so the text never grows.
    let cut = excess.saturating_mul(3).max(TRUNCATED.len() + 3);
    let keep = body.len().saturating_sub(cut);
    let keep = body.floor_char_boundary(keep);
    if keep == body.len() {
        return false;
    }
    let mut shortened = String::with_capacity(keep + TRUNCATED.len());
    shortened.push_str(&body[..keep]);
    shortened.push_str(TRUNCATED);
    *text = shortened;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_context_budget_is_the_share_the_spec_keeps() {
        // §6.3: 24,000 of 32,768 tokens, scaled to the profile's size.
        assert_eq!(PromptBudget::of_ctx_size(32_768).tokens(), 24_000);
        assert_eq!(PromptBudget::of_ctx_size(8_192).tokens(), 6_000);
        assert_eq!(PromptBudget::of_ctx_size(0).tokens(), 0);
    }

    #[test]
    fn a_long_tool_result_is_cut_and_says_so() {
        let mut text = "a".repeat(3_000);
        assert!(truncate(&mut text, 500));
        assert!(text.ends_with(TRUNCATED), "{text}");
        assert!(text.len() < 3_000);
        // Once only the marker remains, there is nothing left to cut.
        let mut marker = TRUNCATED.to_owned();
        assert!(!truncate(&mut marker, 10));
    }
}
