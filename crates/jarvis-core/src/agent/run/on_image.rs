//! An image attached to a request is seen once (ADR-0126). A model that has it
//! still opened its file again. The tools stay in the request, since another
//! list of tools makes the server read the conversation again: such a call does
//! not run, and a model that insists answers with no tool. Another image that a
//! tool gives is followed by the attached ones: a small model that looked at the
//! screen for nothing described the last image it was given.

use jarvis_protocol::{ChatMessage, ChatRequest, ToolCall, ToolContent};

use super::super::attached::extension;
use super::super::ports::PlanGate;
use super::super::prompt::{ANSWER_FROM_IMAGE, PromptBudget, is_attached_paths};

/// What the model reads for a call that opens again an image it has.
const AGAIN: &str = "Not run: you already see this image, right after the request. Answer from it \
     now.";

/// Between the images a tool gave and the attached ones, given again. Words
/// alone did not bring the model back to them.
const ATTACHED_AGAIN: &str = "\n\n[Jarvis: the user attached none of these. This is what they \
     attached, again:]";

/// The answers in a row of which every call was held back, before the tools leave the
/// request: the first says why, and a second means that saying it is not
/// enough (proposed). The server then reads the conversation again.
const HELD_MAX: usize = 2;

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Keeps a turn on the images attached to its request.
#[derive(Debug, Default)]
pub(super) struct OnImage {
    /// The paths of the images the model was given with the request.
    shown: Vec<String>,
    /// How many images they gave.
    images: usize,
    /// The answers in a row of which every call was held back.
    held: usize,
}

impl OnImage {
    /// Given `images` images with the request, read at the paths `shown`.
    pub(super) fn new(shown: &[&str], images: usize) -> Self {
        Self {
            shown: shown.iter().map(|&path| path.to_owned()).collect(),
            images,
            held: 0,
        }
    }

    /// Splits `calls` into those that may run and the answers to those that
    /// would open the attached image again. `messages` is the request so far.
    pub(super) fn split(
        &mut self,
        gate: &dyn PlanGate,
        calls: Calls,
        messages: &[ChatMessage],
    ) -> (Calls, Vec<ChatMessage>) {
        let all_seen = self.images > 0 && attached_images(messages).len() == self.images;
        let (again, run): (Calls, Calls) = calls
            .into_iter()
            .partition(|(_, call)| all_seen && self.opens_again(gate, call));
        let held: Vec<ChatMessage> = again
            .into_iter()
            .map(|(call_id, call)| {
                tracing::info!(tool = %call.tool, "a call held back: the model has this image");
                ChatMessage::Tool {
                    call_id,
                    text: AGAIN.to_owned(),
                }
            })
            .collect();
        if !run.is_empty() {
            self.held = 0;
        } else if !held.is_empty() {
            self.held += 1;
        }
        (run, held)
    }

    /// Makes `request`, after the calls of an answer, about the attached images:
    /// they follow those a tool just gave, and the tools leave it once the model
    /// keeps asking for what is held back. Its next answer can then only come
    /// from the image, and is judged as any other.
    pub(super) fn settle(&self, request: &mut ChatRequest, budget: PromptBudget) {
        self.show_again(&mut request.messages, budget);
        if self.held < HELD_MAX || request.tools.is_empty() {
            return;
        }
        request.tools.clear();
        request
            .messages
            .push(ChatMessage::User(vec![ToolContent::Text {
                text: ANSWER_FROM_IMAGE.to_owned(),
            }]));
    }

    /// Puts the attached images after those a tool just gave, the last message:
    /// a model answers about the last image it sees. They are given again once
    /// at most, and only while `budget` keeps them beside those just given,
    /// which would leave the request otherwise. Older captures may leave it
    /// (`prompt::bound`): the newest and the attached images matter more.
    fn show_again(&self, messages: &mut [ChatMessage], budget: PromptBudget) {
        if self.images == 0 {
            return;
        }
        let most = budget.images_max();
        let given = matches!(messages.last(), Some(ChatMessage::User(_)));
        if given || self.images + newest(messages) > most {
            take_back(messages);
        }
        if !given || 2 * self.images + newest(messages) > most {
            return;
        }
        let attached: Vec<ToolContent> = attached_images(messages).into_iter().cloned().collect();
        if let Some(ChatMessage::User(parts)) = messages.last_mut()
            && attached.len() == self.images
        {
            // The request keeps its own: what the server read of it stays valid.
            parts.push(ToolContent::Text {
                text: ATTACHED_AGAIN.to_owned(),
            });
            parts.extend(attached);
        }
    }

    /// Whether `call` opens an image the model was given with the request.
    fn opens_again(&self, gate: &dyn PlanGate, call: &ToolCall) -> bool {
        self.shown.iter().any(|path| {
            extension(path)
                .and_then(|kind| {
                    gate.opens(&call.plugin_id, &call.tool, &kind.to_ascii_lowercase())
                })
                .and_then(|argument| call.arguments.get(argument)?.as_str())
                .is_some_and(|asked| asked == path)
        })
    }
}

/// The images given with the request that are still in it: a small context may
/// have taken some out.
fn attached_images(messages: &[ChatMessage]) -> Vec<&ToolContent> {
    let request = messages.iter().rev().find_map(|message| match message {
        ChatMessage::User(parts) => parts
            .iter()
            .any(|part| matches!(part, ToolContent::Text { text } if is_attached_paths(text)))
            .then_some(parts),
        _ => None,
    });
    request.map_or_else(Vec::new, |parts| images(parts).collect())
}

/// The images among `parts`.
fn images(parts: &[ToolContent]) -> impl Iterator<Item = &ToolContent> {
    parts
        .iter()
        .filter(|part| matches!(part, ToolContent::Image { .. }))
}

/// How many images the last message of the user's holds, the one that carries
/// what a tool gave.
fn newest(messages: &[ChatMessage]) -> usize {
    let last = messages.iter().rev().find_map(|message| match message {
        ChatMessage::User(parts) => Some(images(parts).count()),
        _ => None,
    });
    last.unwrap_or(0)
}

/// Takes out the attached images that were given again.
fn take_back(messages: &mut [ChatMessage]) {
    for message in messages {
        if let ChatMessage::User(parts) = message
            && let Some(again) = parts.iter().position(
                |part| matches!(part, ToolContent::Text { text } if text == ATTACHED_AGAIN),
            )
        {
            parts.truncate(again);
        }
    }
}
