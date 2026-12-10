//! The context budget of a request (JAR-201): how many estimated tokens one
//! request may carry, and how a conversation that outgrows it is cut.

use jarvis_protocol::{ChatMessage, ToolContent, ToolSpec, link_line_len};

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

    /// What is left for the messages once the tools' definitions, sent with
    /// every request, are counted.
    pub(crate) fn less_tools(self, tools: &[ToolSpec]) -> Self {
        let taken: usize = tools
            .iter()
            .map(|tool| {
                estimated_tokens(&tool.name)
                    + estimated_tokens(&tool.description)
                    + schema_tokens(&tool.input_schema)
            })
            .sum();
        Self {
            tokens: self.tokens.saturating_sub(taken),
        }
    }
}

/// The tokens a text is estimated to take: one per 3 bytes of UTF-8, the
/// estimate the system prompt's budget test uses (decided 2026-12-05,
/// JAR-116). A cautious estimate for prose, not a bound: digits, emoji or
/// non-Latin text can take more.
pub(super) fn estimated_tokens(text: &str) -> usize {
    estimated_bytes(text.len())
}

/// [`estimated_tokens`] of a length already counted, without building the
/// text.
fn estimated_bytes(bytes: usize) -> usize {
    bytes.div_ceil(3)
}

/// The tokens a tool's input schema is estimated to take, counted as it is
/// serialized: the same bytes as `schema.to_string()`, without the `String`.
fn schema_tokens(schema: &serde_json::Value) -> usize {
    /// Adds up the bytes written, and keeps nothing.
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    if serde_json::to_writer(&mut count, schema).is_err() {
        // A JSON value always serializes; count its text if it ever does not.
        return estimated_tokens(&schema.to_string());
    }
    estimated_bytes(count.0)
}

/// The tokens an image is estimated to take (proposed): a 1920×1080 screen
/// capture at one token per 32×32 pixels. The server reads the picture, not
/// its base64 text, which would count a capture for the whole context.
const IMAGE_TOKENS: usize = 2_048;

/// The estimated tokens of one message.
fn message_tokens(message: &ChatMessage) -> usize {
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
        ToolContent::Image { .. } => IMAGE_TOKENS,
        // The line the model reads, not the fields it never gets.
        ToolContent::ResourceLink {
            uri, name, title, ..
        } => estimated_bytes(link_line_len(uri, name, title.as_deref())),
    }
}

/// Replaces a screen capture of the turn taken out of the request.
const IMAGE_REMOVED: &str = "[An older image was removed to fit the context.]";

/// Keeps the newest images the turn's tools returned, as many as half the
/// budget holds and one at least (proposed), and replaces the older ones by a
/// note: they would otherwise push the whole history and every result out.
/// `turn` is the messages that follow the current request.
fn drop_old_images(turn: &mut [ChatMessage], budget: PromptBudget) {
    let mut left = (budget.tokens / 2 / IMAGE_TOKENS).max(1);
    for message in turn.iter_mut().rev() {
        let ChatMessage::User(parts) = message else {
            continue;
        };
        for part in parts.iter_mut().rev() {
            if !matches!(part, ToolContent::Image { .. }) {
                continue;
            }
            if left > 0 {
                left -= 1;
            } else {
                *part = ToolContent::Text {
                    text: IMAGE_REMOVED.to_owned(),
                };
            }
        }
    }
}

/// Tells the model that a tool result was cut to fit the context.
const TRUNCATED: &str = "\n[The result was truncated: it was too long to fit the context.]";

/// The conversation for one request, and the history it may have to give up
/// when the turn grows past the budget.
#[derive(Debug)]
pub(crate) struct Conversation {
    /// The system prompt, the history turns as built, then the current
    /// request: [`bound`] keeps the newest that fit.
    pub(crate) messages: Vec<ChatMessage>,
    /// The number of messages of each history turn kept, oldest first:
    /// [`bound`] drops them whole.
    pub(crate) history_turns: Vec<usize>,
}

/// Brings a request towards `budget`: removes the turn's older images, cuts
/// each tool result to half of it at most (proposed), so one result never
/// pushes the whole conversation out, then drops the oldest history turns,
/// whole, then shortens the longest tool results. An image removed or a result
/// cut tells the model so. The system prompt, the current request and the
/// arguments of the turn's calls are never cut, so a request made of them
/// alone may still pass the budget.
pub(crate) fn bound(
    messages: &mut Vec<ChatMessage>,
    history_turns: &mut Vec<usize>,
    budget: PromptBudget,
) {
    // The system prompt, the history, then the current request.
    let request = 1 + history_turns.iter().sum::<usize>();
    if let Some(turn) = messages.get_mut(request + 1..) {
        drop_old_images(turn, budget);
    }
    let most = budget.tokens / 2;
    for message in messages.iter_mut() {
        if let ChatMessage::Tool { text, .. } = message {
            let tokens = estimated_tokens(text);
            if tokens > most && text.len() > TRUNCATED.len() {
                truncate(text, tokens - most);
            }
        }
    }
    let mut total: usize = messages.iter().map(message_tokens).sum();
    // The history follows the system prompt, oldest first.
    let (mut turns, mut end) = (0, 1);
    for &length in history_turns.iter() {
        if total <= budget.tokens {
            break;
        }
        let dropped: usize = messages[end..end + length].iter().map(message_tokens).sum();
        total -= dropped;
        end += length;
        turns += 1;
    }
    messages.drain(1..end);
    history_turns.drain(..turns);

    while total > budget.tokens {
        // The longest result still longer than the note that would replace it.
        let Some(text) = messages
            .iter_mut()
            .filter_map(|message| match message {
                ChatMessage::Tool { text, .. } if text.len() > TRUNCATED.len() => Some(text),
                _ => None,
            })
            .max_by_key(|text| text.len())
        else {
            break;
        };
        let before = estimated_tokens(text);
        truncate(text, total - budget.tokens);
        total -= before - estimated_tokens(text);
    }
}

/// Cuts at least `excess` tokens' worth of `text` (3 bytes each), or all of
/// it, keeping whole characters, and ends it with the truncation note. A
/// `text` longer than the note always gets shorter.
fn truncate(text: &mut String, excess: usize) {
    let body = text.strip_suffix(TRUNCATED).unwrap_or(text).len();
    // The note's own length on top, so what is added is cut too.
    let cut = excess.saturating_mul(3).saturating_add(TRUNCATED.len() + 3);
    text.truncate(text.floor_char_boundary(body.saturating_sub(cut)));
    text.push_str(TRUNCATED);
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::RequestedToolCall;
    use serde_json::json;

    use super::*;

    fn text(text: &str) -> ToolContent {
        ToolContent::Text {
            text: text.to_owned(),
        }
    }

    /// A system prompt, one past turn of two messages, then a request that
    /// read a result.
    fn turn_with(result: &str, after: Vec<ToolContent>) -> Vec<ChatMessage> {
        let mut messages = vec![
            ChatMessage::System("s".to_owned()),
            ChatMessage::User(vec![text("past request")]),
            ChatMessage::Assistant {
                text: "past answer".to_owned(),
                tool_calls: Vec::new(),
            },
            ChatMessage::User(vec![text("now")]),
            ChatMessage::Assistant {
                text: String::new(),
                tool_calls: vec![RequestedToolCall {
                    id: "m0".into(),
                    name: "screen.look".into(),
                    arguments: "{}".into(),
                }],
            },
            ChatMessage::Tool {
                call_id: "m0".into(),
                text: result.to_owned(),
            },
        ];
        if !after.is_empty() {
            messages.push(ChatMessage::User(after));
        }
        messages
    }

    #[test]
    fn the_context_budget_is_the_share_the_spec_keeps() {
        // §6.3: 24,000 of 32,768 tokens, scaled to the profile's size.
        assert_eq!(PromptBudget::of_ctx_size(32_768).tokens, 24_000);
        assert_eq!(PromptBudget::of_ctx_size(8_192).tokens, 6_000);
        assert_eq!(PromptBudget::of_ctx_size(0).tokens, 0);
    }

    #[test]
    fn a_link_counts_as_the_line_the_model_reads() {
        let link = ToolContent::ResourceLink {
            uri: "https://a.example/page".to_owned(),
            name: "page".to_owned(),
            title: None,
            description: Some("d".repeat(900)),
            mime_type: None,
        };
        assert_eq!(
            part_tokens(&link),
            estimated_tokens("page <https://a.example/page>")
        );
    }

    #[test]
    fn the_tools_definitions_take_their_part() {
        let tool = ToolSpec {
            name: "abc".to_owned(),
            description: "d".repeat(300),
            input_schema: json!({}),
        };
        let left = PromptBudget::of_ctx_size(8_192).less_tools(&[tool]);
        // 1 for the name, 100 for the description, 1 for the schema.
        assert_eq!(left.tokens, 6_000 - 102);
    }

    #[test]
    fn a_schema_counts_what_its_text_takes() {
        for schema in [
            json!({}),
            json!({ "type": "object", "properties": { "query": { "type": "string" } } }),
            json!({ "items": [1, 2.5, true, null, "é"], "nested": { "a": [{}] } }),
        ] {
            assert_eq!(
                schema_tokens(&schema),
                estimated_tokens(&schema.to_string()),
                "{schema}"
            );
        }
    }

    #[test]
    fn a_screen_capture_does_not_push_the_history_out() {
        // A megabyte of base64 is not a third of a million tokens.
        let image = ToolContent::Image {
            mime_type: "image/png".to_owned(),
            data: "A".repeat(1_000_000),
        };
        let mut messages = turn_with("a capture", vec![image]);
        let sent = messages.clone();
        let mut history = vec![2];
        bound(
            &mut messages,
            &mut history,
            PromptBudget::of_ctx_size(8_192),
        );
        assert_eq!(messages, sent);
        assert_eq!(history, [2]);
    }

    #[test]
    fn the_oldest_history_goes_before_a_result_under_half() {
        // A result under half the budget and a past turn that together pass
        // it: the turn goes whole, and the result stays as it is.
        let result = "a".repeat(8_970);
        let mut messages = turn_with(&result, Vec::new());
        messages[1] = ChatMessage::User(vec![text(&"b".repeat(9_300))]);
        let mut history = vec![2];
        let budget = PromptBudget::of_ctx_size(8_192);
        bound(&mut messages, &mut history, budget);
        assert_eq!(history, Vec::<usize>::new());
        assert_eq!(messages.len(), 4, "{messages:?}");
        let Some(ChatMessage::Tool { text, .. }) = messages.last() else {
            panic!("no result");
        };
        assert_eq!(text, &result);
    }

    #[test]
    fn one_huge_result_leaves_room_for_the_conversation() {
        let mut messages = turn_with(&"a".repeat(100_000), Vec::new());
        let mut history = vec![2];
        bound(
            &mut messages,
            &mut history,
            PromptBudget::of_ctx_size(8_192),
        );
        assert_eq!(history, [2]);
        assert_eq!(messages.len(), 6, "{messages:?}");
        assert!(matches!(&messages[5], ChatMessage::Tool { text, .. }
            if estimated_tokens(text) <= 3_000 && text.ends_with(TRUNCATED)));
    }

    #[test]
    fn a_short_result_is_never_made_longer() {
        // Nothing can fit: the system prompt and the request still go.
        let mut messages = turn_with("ok", Vec::new());
        bound(&mut messages, &mut vec![2], PromptBudget::of_ctx_size(0));
        assert_eq!(messages.len(), 4);
        assert!(matches!(&messages[3], ChatMessage::Tool { text, .. } if text == "ok"));
    }
}
