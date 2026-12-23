//! One step's answer from the model: its text streamed as the step lets it
//! out, and its finish, or nothing when it claimed an action and called no
//! tool (`said.rs`).

use jarvis_protocol::{
    ChatError, ChatEvent, ChatFinish, ChatRequest, EngineEvent, FinishReason, Lang,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::leak::LeakGuard;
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
        /// A copied instruction was cut from the text.
        leaked: bool,
    },
    /// It claimed an action and called no tool (`StepText`): dropped unseen
    /// and unheard, so the loop asks again (JAR-413).
    Cut,
}

/// Asks the model and streams the text of the step that `step` lets out.
pub(super) async fn answer(
    parts: &Parts,
    request: &ChatRequest,
    mut step: StepText,
    lang: Lang,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<Answer, Stop> {
    let mut said = false;
    let mut shown = String::new();
    let mut leak = LeakGuard::new(lang);
    let mut stream = race(cancel, parts.model.chat(request))
        .await?
        .map_err(|err| model_failed(&err))?;
    loop {
        match race(cancel, stream.next()).await? {
            Ok(Some(ChatEvent::Text(delta))) => {
                if let Some(out) = step.feed(&delta) {
                    show(&mut leak, &out, &mut said, &mut shown, cancel, events).await?;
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
                    show(&mut leak, &rest, &mut said, &mut shown, cancel, events).await?;
                }
                let tail = leak.finish();
                if !tail.is_empty() {
                    said |= !tail.trim().is_empty();
                    shown.push_str(&tail);
                    emit(events, cancel, EngineEvent::TextDelta(tail)).await?;
                }
                let leaked = leak.leaked();
                let text = if leaked { shown } else { text };
                return Ok(Answer::Given {
                    text,
                    finish,
                    said,
                    leaked,
                });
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

/// Passes `out` through `leak`, sends what it lets out, and keeps what was
/// said and shown.
async fn show(
    leak: &mut LeakGuard,
    out: &str,
    said: &mut bool,
    shown: &mut String,
    cancel: &CancellationToken,
    events: &mpsc::Sender<EngineEvent>,
) -> Result<(), Stop> {
    let out = leak.feed(out);
    if out.is_empty() {
        return Ok(());
    }
    *said |= !out.trim().is_empty();
    shown.push_str(&out);
    emit(events, cancel, EngineEvent::TextDelta(out)).await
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
