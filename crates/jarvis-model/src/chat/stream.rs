//! [`ChatStream`]: reads the answer of a chat request, event by event.

use std::collections::VecDeque;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::BoxStream;
use jarvis_protocol::{
    AnswerStream, ChatError, ChatEvent, ChatFinish, FinishReason, RequestedToolCall, TokenUsage,
};
use reqwest::{Body, Response};
use sse_stream::{Sse, SseStream};
use tokio::time::{Instant, timeout_at};

use super::silence::{SILENCE_LIMIT, silent};
use super::wire::{Chunk, Timings, ToolCallDelta, Usage};

/// The server-sent events of a response body.
type Events = BoxStream<'static, Result<Sse, sse_stream::Error>>;

/// The streamed answer of a chat request. Drop it to interrupt the request.
///
/// The body is read as server-sent events by `sse-stream`, which follows
/// the WHATWG algorithm: comments (llama-server's pings) are skipped, the
/// `data:` lines of one event are joined, any line ending is accepted.
pub struct ChatStream {
    events: Events,
    ready: VecDeque<ChatEvent>,
    calls: Vec<PartialCall>,
    reason: Option<FinishReason>,
    usage: Option<Usage>,
    timings: Option<Timings>,
    /// The last live speed given, in whole tokens per second.
    shown_speed: Option<f32>,
    finished: bool,
}

impl std::fmt::Debug for ChatStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatStream")
            .field("calls", &self.calls)
            .field("reason", &self.reason)
            .field("finished", &self.finished)
            .finish_non_exhaustive()
    }
}

/// A tool call being rebuilt from its pieces.
#[derive(Debug, Default)]
struct PartialCall {
    id: Option<String>,
    name: String,
    arguments: String,
}

impl ChatStream {
    pub(super) fn new(response: Response) -> Self {
        Self::from_events(SseStream::new(Body::from(response)).boxed())
    }

    /// The answer carried by `events`; tests give them without a server.
    fn from_events(events: Events) -> Self {
        Self {
            events,
            ready: VecDeque::new(),
            calls: Vec::new(),
            reason: None,
            usage: None,
            timings: None,
            shown_speed: None,
            finished: false,
        }
    }

    /// The next event, or `None` after [`ChatEvent::Finished`].
    ///
    /// # Errors
    ///
    /// [`ChatError::Connection`] when the connection breaks or gives no
    /// payload within the silence limit, and
    /// [`ChatError::Protocol`] when a chunk cannot be read or the stream
    /// ends before the model finished. An error the server sends inside the
    /// stream gives [`ChatError::ContextFull`] or [`ChatError::Status`].
    pub async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        // Counted while the next event is awaited only, not while the reader
        // is busy with the last one.
        let mut deadline = Instant::now() + SILENCE_LIMIT;
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Ok(Some(event));
            }
            if self.finished {
                return Ok(None);
            }
            let event = timeout_at(deadline, self.events.next())
                .await
                .map_err(|_elapsed| silent())?;
            match event {
                // An event without data (`event:`, `id:` alone) says nothing.
                Some(Ok(event)) => {
                    if let Some(payload) = event.data {
                        self.read(&payload)?;
                        deadline = Instant::now() + SILENCE_LIMIT;
                    }
                }
                Some(Err(sse_stream::Error::Body(err))) => {
                    return Err(ChatError::Connection(err.to_string()));
                }
                Some(Err(err)) => return Err(ChatError::Protocol(err.to_string())),
                // Closed without `[DONE]`: fine once the model has finished.
                None if self.reason.is_some() => self.finish(),
                None => {
                    return Err(ChatError::Protocol(
                        "the stream ended before the answer".to_owned(),
                    ));
                }
            }
        }
    }

    /// Takes one `data:` payload.
    fn read(&mut self, payload: &str) -> Result<(), ChatError> {
        if self.finished {
            return Ok(());
        }
        if payload.trim() == "[DONE]" {
            self.finish();
            return Ok(());
        }
        let chunk: Chunk =
            serde_json::from_str(payload).map_err(|err| ChatError::Protocol(err.to_string()))?;
        if let Some(error) = chunk.error {
            // llama-server always gives the code; 500 is its own default.
            let status = error.code.unwrap_or(500);
            return Err(error.into_chat_error(status));
        }
        self.usage = chunk.usage.or(self.usage);
        self.timings = chunk.timings.or(self.timings);
        // The usage chunk carries no choice: its speed goes with `Finished`.
        let live = chunk
            .timings
            .filter(|_| !chunk.choices.is_empty())
            .and_then(Timings::speed);
        for choice in chunk.choices {
            let delta = choice.delta;
            if let Some(text) = delta.reasoning_content.filter(|text| !text.is_empty()) {
                self.ready.push_back(ChatEvent::Reasoning(text));
            }
            if let Some(text) = delta.content.filter(|text| !text.is_empty()) {
                self.ready.push_back(ChatEvent::Text(text));
            }
            for piece in delta.tool_calls {
                self.add_piece(piece)?;
            }
            if let Some(reason) = choice.finish_reason {
                self.reason = Some(finish_reason(&reason));
            }
        }
        // Only when the whole number the HUD shows changes: an event per
        // token would take half the room of the turn's bounded queue.
        if let Some(speed) = live
            && self.shown_speed != Some(speed.round())
        {
            self.shown_speed = Some(speed.round());
            self.ready.push_back(ChatEvent::Speed(speed));
        }
        Ok(())
    }

    /// Appends a piece to the call its `index` names. A new call takes the
    /// next index: a jump is refused, so a bogus index cannot make the
    /// stream allocate without limit.
    fn add_piece(&mut self, piece: ToolCallDelta) -> Result<(), ChatError> {
        if piece.index == self.calls.len() {
            self.calls.push(PartialCall::default());
        }
        let Some(call) = self.calls.get_mut(piece.index) else {
            return Err(ChatError::Protocol(format!(
                "tool call index {} skips a call",
                piece.index
            )));
        };
        if let Some(id) = piece.id {
            call.id = Some(id);
        }
        if let Some(function) = piece.function {
            call.name.push_str(&function.name.unwrap_or_default());
            call.arguments
                .push_str(&function.arguments.unwrap_or_default());
        }
        Ok(())
    }

    /// Queues [`ChatEvent::Finished`] with everything gathered.
    fn finish(&mut self) {
        let tool_calls: Vec<RequestedToolCall> = std::mem::take(&mut self.calls)
            .into_iter()
            .enumerate()
            .map(|(index, call)| RequestedToolCall {
                id: call.id.unwrap_or_else(|| format!("call_{index}")),
                name: call.name,
                arguments: call.arguments,
            })
            .collect();
        let reason = self.reason.take().unwrap_or(if tool_calls.is_empty() {
            FinishReason::Stop
        } else {
            FinishReason::ToolCalls
        });
        let usage = self.usage.map(|usage| TokenUsage {
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            tokens_per_second: self.timings.and_then(Timings::speed),
        });
        self.ready.push_back(ChatEvent::Finished(ChatFinish {
            reason,
            tool_calls,
            usage,
        }));
        self.finished = true;
    }
}

#[async_trait]
impl AnswerStream for ChatStream {
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        ChatStream::next(self).await
    }
}

fn finish_reason(reason: &str) -> FinishReason {
    match reason {
        "stop" => FinishReason::Stop,
        // llama.cpp's function-calling doc shows "tool" in an example;
        // OpenAI's reference says "tool_calls".
        "tool_calls" | "tool" => FinishReason::ToolCalls,
        "length" => FinishReason::Length,
        other => FinishReason::Other(other.to_owned()),
    }
}

#[cfg(test)]
mod tests;
