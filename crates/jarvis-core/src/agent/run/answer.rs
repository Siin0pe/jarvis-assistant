//! One step's answer from the model: its text streamed as the step lets it
//! out, and its finish, or nothing when it claimed an action and called no
//! tool (`said.rs`).

use jarvis_protocol::{
    ChatError, ChatEvent, ChatFinish, ChatRequest, EngineEvent, FinishReason, ToolChoice,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::parts::Parts;
use super::said::{Ended, StepEnd, StepText};
use super::stop::{Stop, emit, race};

/// What the model answered in one step.
pub(super) enum Answer {
    /// Its whole text, its finish, and whether any of its text was said.
    Given {
        text: String,
        finish: ChatFinish,
        said: bool,
    },
    /// It claimed an action and called no tool (`StepText`): dropped unseen
    /// and unheard, so the loop asks again (JAR-413).
    Cut,
}

/// Asks the model and streams the text of the step that `step` lets out;
/// before a required call, nothing.
pub(super) async fn answer(
    parts: &Parts,
    request: &ChatRequest,
    mut step: StepText,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Answer, Stop> {
    if request.tool_choice == ToolChoice::Required {
        step = StepText::until_call();
    }
    let mut said = false;
    let mut stream = race(cancel, parts.model.chat(request))
        .await?
        .map_err(|err| model_failed(&err))?;
    loop {
        match race(cancel, stream.next()).await? {
            Ok(Some(ChatEvent::Text(delta))) => {
                if let Some(out) = step.feed(&delta) {
                    said |= !out.trim().is_empty();
                    emit(events, cancel, EngineEvent::TextDelta(out)).await?;
                }
            }
            Ok(Some(ChatEvent::Speed(speed))) => {
                emit(events, cancel, EngineEvent::Speed(speed)).await?;
            }
            // Thinking is not shown nor spoken.
            Ok(Some(ChatEvent::Reasoning(_))) => {}
            Ok(Some(ChatEvent::Finished(finish))) => {
                // A cut answer runs none of its calls: its text stays.
                let end = if finish.reason == FinishReason::Length {
                    StepEnd::Length
                } else if finish.tool_calls.is_empty() {
                    StepEnd::Answer
                } else {
                    StepEnd::Calls
                };
                let Ended::Kept { text, rest } = step.finish(end) else {
                    return Ok(Answer::Cut);
                };
                if let Some(rest) = rest {
                    said |= !rest.trim().is_empty();
                    emit(events, cancel, EngineEvent::TextDelta(rest)).await?;
                }
                return Ok(Answer::Given { text, finish, said });
            }
            Ok(None) => {
                return Err(Stop::Failed(
                    "the answer ended without finishing".to_owned(),
                ));
            }
            Err(err) => return Err(model_failed(&err)),
        }
    }
}

/// How the turn stops on a model's error: a request past the context is told
/// to the user.
fn model_failed(err: &ChatError) -> Stop {
    match err {
        ChatError::ContextFull(_) => Stop::ContextFull(err.to_string()),
        ChatError::Connection(_)
        | ChatError::Unauthorized
        | ChatError::Status { .. }
        | ChatError::Protocol(_) => Stop::Failed(err.to_string()),
    }
}
