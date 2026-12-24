//! A request about an attached image is answered from that image (ADR-0126).
//! Given one, the 4B model still looked at the screen, up to three times, and
//! described that. The tools that show the screen stay in the request, since
//! another list of tools makes the server read the conversation again: their
//! calls do not run, and a model that insists answers with no tool.

use jarvis_protocol::{ChatMessage, ChatRequest, ToolCall, ToolContent, UserInput};

use super::super::attached::{extension, is_image, is_other_image, names_the_screen};
use super::super::ports::PlanGate;
use super::super::prompt::{ANSWER_FROM_IMAGE, input_text, is_attached_paths};

/// What the model reads for a look at the screen, given the image.
const SEEN: &str = "Not run: the user asks about the image attached to the request, not about the \
     screen, and you already see it, right after the request. Answer from that image now.";

/// What the model reads for a look at the screen, with no image to see.
const NOT_OPENED: &str = "Not run: the user asks about the image attached to the request, not \
     about the screen. That image could not be opened: say so, and describe nothing.";

/// What the model reads for a look at the screen, with an image of a kind the
/// core opens with no tool.
const UNREAD: &str = "Not run: the user asks about the image attached to the request, not about \
     the screen, and you do not see it. Read its file, or say that it could not be opened; \
     describe nothing you do not see.";

/// What the model reads for a call that opens again an image it has.
const AGAIN: &str = "Not run: you already see this image, right after the request. Answer from it \
     now.";

/// The answers in a row of which every call was held back, before the tools leave the
/// request: the first says why, and a second means that saying it is not
/// enough (proposed). The server then reads the conversation again.
const HELD_MAX: usize = 2;

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Keeps a turn on the images attached to its request.
#[derive(Debug, Default)]
pub(super) struct OnImage {
    /// What a look at the screen reads while the model sees no image attached;
    /// `None` when the request holds none, or names the screen.
    instead_of_screen: Option<&'static str>,
    /// The paths of the images the model was given with the request.
    shown: Vec<String>,
    /// How many images they gave.
    images: usize,
    /// The answers in a row of which every call was held back.
    held: usize,
}

impl OnImage {
    /// For the request `input`, given `images` read at the paths `shown`.
    pub(super) fn new(input: &UserInput, shown: &[&str], images: usize) -> Self {
        let has = |kind: fn(&str) -> bool| {
            input
                .attachments()
                .is_some_and(|files| files.paths().iter().any(|path| kind(path)))
        };
        let unseen = if has(is_image) {
            Some(NOT_OPENED)
        } else {
            has(is_other_image).then_some(UNREAD)
        };
        Self {
            instead_of_screen: unseen.filter(|_| !names_the_screen(input_text(input))),
            shown: shown.iter().map(|&path| path.to_owned()).collect(),
            images,
            held: 0,
        }
    }

    /// Splits `calls` into those that may run and the answers to those that
    /// would show the screen in place of the attached image, or that image
    /// again. `messages` is the request so far.
    pub(super) fn split(
        &mut self,
        gate: &dyn PlanGate,
        calls: Calls,
        messages: &[ChatMessage],
    ) -> (Calls, Vec<ChatMessage>) {
        let left = self.left(messages);
        let seen = left > 0;
        let mut run = Calls::with_capacity(calls.len());
        let mut held = Vec::new();
        for (call_id, call) in calls {
            let instead = self.instead_of_screen.filter(|_| gate.shows_screen(&call));
            let text = if let Some(unseen) = instead {
                if seen { SEEN } else { unseen }
            } else if seen && left == self.images && self.opens_again(gate, &call) {
                AGAIN
            } else {
                run.push((call_id, call));
                continue;
            };
            tracing::info!(tool = %call.tool, seen, "a call held back: the request is about its image");
            held.push(ChatMessage::Tool {
                call_id,
                text: text.to_owned(),
            });
        }
        if !run.is_empty() {
            self.held = 0;
        } else if !held.is_empty() {
            self.held += 1;
        }
        (run, held)
    }

    /// Takes the tools out of `request` once the model keeps asking for what is
    /// held back: its next answer can only come from the image, and is judged
    /// as any other.
    pub(super) fn settle(&self, request: &mut ChatRequest) {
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

    /// How many images given with the request are still in it: a small
    /// context may have taken some out.
    fn left(&self, messages: &[ChatMessage]) -> usize {
        if self.images == 0 {
            return 0;
        }
        let request = messages.iter().rev().find_map(|message| match message {
            ChatMessage::User(parts) => parts
                .iter()
                .any(|part| matches!(part, ToolContent::Text { text } if is_attached_paths(text)))
                .then_some(parts),
            _ => None,
        });
        request.map_or(0, |parts| {
            let images = parts
                .iter()
                .filter(|part| matches!(part, ToolContent::Image { .. }));
            images.count()
        })
    }
}
