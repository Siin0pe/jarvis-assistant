//! The context budget of a request: how many estimated tokens one
//! request may carry, and how a conversation that outgrows it is cut.

use jarvis_protocol::{ChatMessage, ScreenReading, ToolContent, ToolSpec, link_line_len};

/// The profile's context size the budget is computed from (spec §6.3).
pub(crate) const CONTEXT_TOKENS: usize = jarvis_protocol::CATALOGUE_CONTEXT as usize;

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
        let taken: usize = tools.iter().map(tool_tokens).sum();
        Self {
            tokens: self.tokens.saturating_sub(taken),
        }
    }

    /// The most bytes one tool result keeps in the request ([`bound`]).
    pub(crate) fn result_bytes(self) -> usize {
        (self.tokens / 2).saturating_mul(BYTES_PER_TOKEN)
    }

    /// The bytes of a long file read in one request (proposed): a third of the
    /// budget, 24,000 bytes at 32,768 tokens. Figures alone take up to a token
    /// for each byte, three times the estimate: such a part still fits.
    pub(crate) fn part_bytes(self) -> usize {
        self.tokens.min(PROMPT_TOKENS) / 3 * BYTES_PER_TOKEN
    }

    /// The most images of a turn a request keeps ([`drop_old_images`]).
    pub(crate) fn images_max(self) -> usize {
        (self.tokens / 2 / IMAGE_TOKENS).max(1)
    }

    /// The estimated tokens the tools' definitions may take (proposed): half
    /// the budget, as for one tool result, so the conversation always keeps
    /// the other half. A context above 32k gives them no more: more tools
    /// make the model choose worse.
    pub(crate) fn tools_share(self) -> usize {
        self.tokens.min(PROMPT_TOKENS) / 2
    }
}

/// The estimated tokens of one tool's definition, as the request carries it.
pub(crate) fn tool_tokens(tool: &ToolSpec) -> usize {
    estimated_tokens(&tool.name)
        + estimated_tokens(&tool.description)
        + schema_tokens(&tool.input_schema)
}

/// Checks that a request bounded by [`bound`] fits the model's context of
/// `ctx_size` tokens, its tools' definitions included. What [`bound`] never
/// cuts (the system prompt, the current request, the arguments of the turn's
/// calls) can still pass it: such a request is refused here, never sent to
/// be refused by the server.
///
/// # Errors
///
/// Why the request does not fit, with its estimated size.
pub(crate) fn fits(
    messages: &[ChatMessage],
    tools: &[ToolSpec],
    ctx_size: u32,
) -> Result<(), String> {
    let needed = messages.iter().map(message_tokens).sum::<usize>()
        + tools.iter().map(tool_tokens).sum::<usize>();
    let context = usize::try_from(ctx_size).unwrap_or(usize::MAX);
    if needed > context {
        return Err(format!(
            "the request takes about {needed} tokens, more than the model's context of {context} tokens"
        ));
    }
    Ok(())
}

/// The bytes of text one token is estimated to take.
const BYTES_PER_TOKEN: usize = 3;

/// The tokens a text is estimated to take: one per 3 bytes of UTF-8, the
/// estimate the system prompt's budget test uses. A cautious estimate for
/// prose, not a bound: digits, emoji or non-Latin text can take more.
pub(crate) fn estimated_tokens(text: &str) -> usize {
    estimated_bytes(text.len())
}

/// [`estimated_tokens`] of a length already counted, without building the
/// text.
fn estimated_bytes(bytes: usize) -> usize {
    bytes.div_ceil(BYTES_PER_TOKEN)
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

/// The tokens an image is estimated to take: the most the server gives one
/// (`--image-max-tokens`), in the reading that gives the most. It reads the
/// picture, not its base64 text, which would count a capture for the whole
/// context.
const IMAGE_TOKENS: usize = ScreenReading::Precise.image_max_tokens() as usize;

/// The most images one request may be about, so that the model still sees
/// the first when it answers: what half the budget holds
/// ([`drop_old_images`]) once the tools took their half.
pub(crate) const IMAGES_MAX: usize = PROMPT_TOKENS / 2 / 2 / IMAGE_TOKENS;

/// The estimated tokens of one message.
fn message_tokens(message: &ChatMessage) -> usize {
    match message {
        ChatMessage::System(text) | ChatMessage::Context(text) | ChatMessage::Tool { text, .. } => {
            estimated_tokens(text)
        }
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

/// Replaces an image of the turn taken out of the request.
const IMAGE_REMOVED: &str = "[An older image was removed to fit the context: you cannot see it \
any more. Tell the user which images your answer is about.]";

/// Keeps as many images of the turn as half the budget holds, and one at
/// least (proposed), and replaces the others by a note: they would otherwise
/// push the whole history and every result out. The images of the request,
/// the first message of `turn`, are what the user asks about, so they keep
/// their place and the tools' older ones leave first. The newest of the tools'
/// always stays, or the model would never see what it just asked for.
fn drop_old_images(turn: &mut [ChatMessage], budget: PromptBudget) {
    let Some((request, after)) = turn.split_first_mut() else {
        return;
    };
    let most = budget.images_max();
    let attached = keep_newest_images(std::slice::from_mut(request), most);
    keep_newest_images(after, (most - attached).max(1));
}

/// Keeps the newest `most` images of `messages` and replaces the older ones by
/// a note; returns how many it kept.
fn keep_newest_images(messages: &mut [ChatMessage], most: usize) -> usize {
    let mut kept = 0;
    for message in messages.iter_mut().rev() {
        let ChatMessage::User(parts) = message else {
            continue;
        };
        for part in parts.iter_mut().rev() {
            if !matches!(part, ToolContent::Image { .. }) {
                continue;
            }
            if kept < most {
                kept += 1;
            } else {
                *part = ToolContent::Text {
                    text: IMAGE_REMOVED.to_owned(),
                };
            }
        }
    }
    kept
}

/// Tells the model that a tool result was cut to fit the context.
const TRUNCATED: &str = "\n[The result was truncated: it was too long to fit the context.]";

/// The conversation for one request, and the history it may have to give up
/// when the turn grows past the budget.
#[derive(Debug)]
pub(crate) struct Conversation {
    /// The system prompt, the history turns as built, then the current
    /// request after its context: [`bound`] keeps the newest that fit.
    pub(crate) messages: Vec<ChatMessage>,
    /// The number of messages of each history turn kept, oldest first:
    /// [`bound`] drops them whole.
    pub(crate) history_turns: Vec<usize>,
}

/// Brings a request towards `budget`: removes the turn's older images, cuts
/// each tool result to half of it at most (proposed), so one result never
/// pushes the whole conversation out, then drops the oldest history turns,
/// whole, then shortens the long tool results, the oldest first: a file read in
/// several calls keeps the part just read. An image removed or a result
/// cut tells the model so. The system prompt, the current request and the
/// arguments of the turn's calls are never cut, so a request made of them
/// alone may still pass the budget.
pub(crate) fn bound(
    messages: &mut Vec<ChatMessage>,
    history_turns: &mut Vec<usize>,
    budget: PromptBudget,
) {
    // The system prompt, the history, the request's context, then the request.
    let request = 2 + history_turns.iter().sum::<usize>();
    if let Some(turn) = messages.get_mut(request..) {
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
        let mut results: Vec<&mut String> = messages.iter_mut().filter_map(shortenable).collect();
        let longest = results.iter().map(|text| text.len()).max().unwrap_or(0);
        // The oldest of the long ones (at least half the longest, proposed),
        // so a short one is never cut to spare a long one.
        let Some(text) = results
            .iter_mut()
            .find(|text| text.len() >= longest.div_ceil(2))
        else {
            break;
        };
        let before = estimated_tokens(text);
        truncate(text, total - budget.tokens);
        total -= before - estimated_tokens(text);
    }
}

/// The text of a tool result longer than the note that would replace it.
fn shortenable(message: &mut ChatMessage) -> Option<&mut String> {
    match message {
        ChatMessage::Tool { text, .. } if text.len() > TRUNCATED.len() => Some(text),
        ChatMessage::System(_)
        | ChatMessage::Context(_)
        | ChatMessage::User(_)
        | ChatMessage::Assistant { .. }
        | ChatMessage::Tool { .. } => None,
    }
}

/// Cuts at least `excess` tokens' worth of `text` (3 bytes each), or all of
/// it, keeping whole characters, and ends it with the truncation note. A
/// `text` longer than the note always gets shorter.
fn truncate(text: &mut String, excess: usize) {
    let body = text.trim_suffix(TRUNCATED).len();
    // The note's own length on top, so what is added is cut too.
    let cut = excess.saturating_mul(3).saturating_add(TRUNCATED.len() + 3);
    text.truncate(text.floor_char_boundary(body.saturating_sub(cut)));
    text.push_str(TRUNCATED);
}

#[cfg(test)]
mod tests;
