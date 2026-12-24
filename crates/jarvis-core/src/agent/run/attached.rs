//! The files attached to a request, opened before the model reads it
//! (ADR-0126).
//!
//! Left to the model, a file may never be opened: it calls another tool first,
//! or answers at once. The core opens
//! each file with the tool whose manifest says it opens its kind, as a call
//! like any other: reviewed by the gate, shown, recorded. An image goes in the
//! user's own message, beside the question; anything else is the result of its
//! call, which is never taken for the user's words (`agent/given.rs`).

use jarvis_protocol::{
    ChatMessage, EngineEvent, RequestedToolCall, ToolCall, ToolContent, TurnContext,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::attached::is_image;
use super::super::calls::CallReader;
use super::super::prompt::OpenedFiles;
use super::deferred::Deferred;
use super::parts::Parts;
use super::plan::{PlanEnd, Within, push_answers, run_calls};
use super::stop::Stop;

/// What opening the files changes for the rest of the turn.
#[derive(Default)]
pub(super) struct Opening {
    /// How the plan of these reads ended; `None` when nothing was to open.
    pub(super) end: Option<PlanEnd>,
    /// The tools whose results, text from outside, the model reads from the
    /// start (ADR-0030).
    pub(super) untrusted_sources: Vec<String>,
}

/// Opens the files attached to the request of `context`, the last of
/// `messages`, and gives them to the model there.
///
/// A file no running tool opens stays a path, as does an image for a model
/// with no vision projector: the server would refuse the whole request.
pub(super) async fn open(
    parts: &Parts,
    context: &TurnContext,
    reader: &mut CallReader<'_>,
    messages: &mut Vec<ChatMessage>,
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
            None => opened.unread.push(path),
        }
    }
    if calls.is_empty() {
        return Ok(Opening::default());
    }
    let asked: Vec<RequestedToolCall> = calls.iter().map(|(_, call)| requested(call)).collect();
    // The core names the tool: nothing waits to be loaded.
    let deferred = Deferred::default();
    let within = Within::new(&context.turn, &deferred);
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
    if let Some(ChatMessage::User(request)) = messages.last_mut() {
        opened.put_in(request, images).map_err(Stop::Failed)?;
    }
    if !tool_calls.is_empty() {
        messages.push(ChatMessage::Assistant {
            text: String::new(),
            tool_calls,
        });
        push_answers(messages, told);
    }
    Ok(Opening {
        end: Some(outcome.end),
        untrusted_sources,
    })
}

/// `call` as the model would have asked for it.
fn requested(call: &ToolCall) -> RequestedToolCall {
    RequestedToolCall {
        id: call.id.as_str().to_owned(),
        name: call.tool.clone(),
        arguments: call.arguments.to_string(),
    }
}
