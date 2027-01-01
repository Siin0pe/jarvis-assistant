//! One step's answer from the model: its text streamed as it comes, and its
//! finish.

use jarvis_protocol::{ChatError, ChatEvent, ChatFinish, ChatRequest, EngineEvent};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::parts::Parts;
use super::stop::{Stop, emit, race};

/// What the model answered in one step.
pub(super) struct Answer {
    /// Its whole text.
    pub(super) text: String,
    pub(super) finish: ChatFinish,
}

/// Asks the model and streams the text of the step.
pub(super) async fn answer(
    parts: &Parts,
    request: &ChatRequest,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Answer, Stop> {
    let mut text = String::new();
    let mut stream = race(cancel, parts.model.chat(request))
        .await?
        .map_err(|err| model_failed(&err))?;
    loop {
        match race(cancel, stream.next()).await? {
            Ok(Some(ChatEvent::Text(delta))) => {
                if !delta.is_empty() {
                    text.push_str(&delta);
                    emit(events, cancel, EngineEvent::TextDelta(delta)).await?;
                }
            }
            Ok(Some(ChatEvent::Speed(speed))) => {
                emit(events, cancel, EngineEvent::Speed(speed)).await?;
            }
            // Thinking is not shown nor spoken.
            Ok(Some(ChatEvent::Reasoning(_))) => {}
            Ok(Some(ChatEvent::Finished(finish))) => return Ok(Answer { text, finish }),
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
