//! The files attached to a request, opened before the model reads it
//! (ADR-0126).
//!
//! Left to the model, a file may never be opened: it calls another tool first,
//! or answers at once. The core opens each file with the tool whose manifest
//! says it opens its kind, as a call like any other: reviewed by the gate,
//! shown, recorded. An image goes in the user's own message, beside the
//! question; anything else is the result of its call, which is never taken for
//! the user's words (`agent/given.rs`).

use jarvis_protocol::{
    ChatMessage, EngineEvent, RequestedToolCall, ToolCall, ToolContent, TurnContext,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::attached::is_image;
use super::super::calls::CallReader;
use super::super::claims::Told;
use super::super::prompt::OpenedFiles;
use super::deferred::Deferred;
use super::ending::{Unseen, say_unseen};
use super::long_file::Reading;
use super::on_image::OnImage;
use super::parts::Parts;
use super::plan::{Calls, PlanEnd, Within, push_answers, run_calls};
use super::sight::Sight;
use super::stop::Stop;

/// What opening the files changes for the rest of the turn.
#[derive(Default)]
pub(super) struct Opening {
    /// How the plan of these reads ended; `None` when nothing was to open.
    pub(super) end: Option<PlanEnd>,
    /// How these reads went: an image nobody opened is one that did not.
    pub(super) calls: Calls,
    /// The tools whose results, text from outside, the model has read in the
    /// turn: the steps after add theirs (ADR-0030).
    pub(super) untrusted_sources: Vec<String>,
    /// What keeps the turn on the images attached.
    pub(super) on_image: OnImage,
    /// What Jarvis told the user it could not see, if anything.
    told: Option<Told>,
}

impl Opening {
    /// What the next answer leaves out. Once a tool ran (`acted`), a file the
    /// answer speaks of may be one it found. `goes_on`: the answer goes on from
    /// words already said (`written.rs`).
    pub(super) fn sight(&self, acted: bool, goes_on: bool) -> Sight {
        let told = self
            .told
            .map(|told| if acted { Told::Images } else { told });
        if goes_on {
            Sight::going_on(told)
        } else {
            Sight::new(told)
        }
    }
}

/// Opens the files attached to the request of `context`, the last of
/// `messages`, and gives them to the model there.
///
/// A file no running tool opens stays a path. An image is then one the model
/// cannot see, as any is for a model with no vision projector, whose server
/// would refuse the whole request: Jarvis tells the user.
pub(super) async fn open(
    parts: &Parts,
    context: &TurnContext,
    reader: &mut CallReader<'_>,
    messages: &mut Vec<ChatMessage>,
    reading: &mut Reading,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Opening, Stop> {
    let Some(files) = context.turn.input.attachments() else {
        return Ok(Opening::default());
    };
    let sees = context.profile.mmproj.is_some();
    let mut opened = OpenedFiles::default();
    let (mut paths, mut calls) = (Vec::new(), Vec::new());
    for path in files.paths() {
        let call = if sees || !is_image(path) {
            reader.opening(&*parts.gate, path)
        } else {
            None
        };
        match call {
            Some(call) => {
                paths.push(path.as_str());
                calls.push((call.id.as_str().to_owned(), call));
            }
            None if is_image(path) => opened.unseen.push(path),
            None => opened.unread.push(path),
        }
    }
    if !opened.unseen.is_empty() {
        let why = if sees {
            Unseen::NoTool
        } else {
            Unseen::BlindModel
        };
        tracing::warn!(
            images = opened.unseen.len(),
            ?why,
            "attached images not opened"
        );
        say_unseen(context.turn.lang, why, &opened.unseen, cancel, events).await?;
    }
    if calls.is_empty() {
        put_in(&opened, messages, Vec::new())?;
        // Jarvis said nothing of a text it did not open: the model does.
        let told = if opened.unread.is_empty() {
            Told::Files
        } else {
            Told::Images
        };
        return Ok(Opening {
            on_image: OnImage::default(),
            told: (!opened.unseen.is_empty()).then_some(told),
            calls: missing(&opened),
            ..Opening::default()
        });
    }
    let asked: Vec<RequestedToolCall> = calls.iter().map(|(_, call)| requested(call)).collect();
    // The core names the tool: nothing waits to be loaded.
    let deferred = Deferred::default();
    let within = Within::new(&context.turn, &deferred, reading);
    let mut untrusted_sources = Vec::new();
    let (outcome, answers) = run_calls(
        parts,
        within,
        calls,
        cancel,
        events,
        messages,
        &mut untrusted_sources,
    )
    .await?;

    let mut images: Vec<ToolContent> = Vec::new();
    let (mut tool_calls, mut told) = (Vec::new(), Vec::new());
    for ((path, call), answer) in paths.into_iter().zip(asked).zip(answers) {
        match answer.into_images() {
            Ok(shown) => {
                opened.shown.push(path);
                images.extend(shown);
            }
            Err(answer) => {
                opened.read.push(path);
                tool_calls.push(call);
                told.push(answer);
            }
        }
    }
    let on_image = OnImage::new(&opened.shown, images.len());
    let unseen = (!opened.unseen.is_empty()).then_some(Told::Images);
    let calls = outcome.calls.max(missing(&opened));
    put_in(&opened, messages, images)?;
    if !tool_calls.is_empty() {
        messages.push(ChatMessage::Assistant {
            text: String::new(),
            tool_calls,
        });
        push_answers(messages, told);
    }
    Ok(Opening {
        end: Some(outcome.end),
        calls,
        untrusted_sources,
        on_image,
        told: unseen,
    })
}

/// What a file of `opened` that no tool opens counts for among the calls.
fn missing(opened: &OpenedFiles<'_>) -> Calls {
    if opened.unseen.is_empty() && opened.unread.is_empty() {
        Calls::NoneRan
    } else {
        Calls::NotAllDone
    }
}

/// Puts `images` and the note of `opened` in the request, the last of
/// `messages`.
fn put_in(
    opened: &OpenedFiles<'_>,
    messages: &mut [ChatMessage],
    images: Vec<ToolContent>,
) -> Result<(), Stop> {
    match messages.last_mut() {
        Some(ChatMessage::User(request)) => opened.put_in(request, images).map_err(Stop::Failed),
        _ => Ok(()),
    }
}

/// `call` as the model would have asked for it.
fn requested(call: &ToolCall) -> RequestedToolCall {
    RequestedToolCall {
        id: call.id.as_str().to_owned(),
        name: call.tool.clone(),
        arguments: call.arguments.to_string(),
    }
}
