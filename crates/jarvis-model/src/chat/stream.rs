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
    /// [`ChatError::Connection`] when the connection breaks, and
    /// [`ChatError::Protocol`] when a chunk cannot be read or the stream
    /// ends before the model finished.
    pub async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Ok(Some(event));
            }
            if self.finished {
                return Ok(None);
            }
            match self.events.next().await {
                // An event without data (`event:`, `id:` alone) says nothing.
                Some(Ok(event)) => {
                    if let Some(payload) = event.data {
                        self.read(&payload)?;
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
mod tests {
    use std::convert::Infallible;
    use std::io::Cursor;

    use proptest::prelude::*;
    use proptest::sample::select;
    use serde_json::{Value, json};
    use sse_stream::SseByteStream;

    use super::*;

    /// An answer whose `body` arrives cut at `cuts`: byte offsets, taken
    /// modulo the length, so a cut may fall inside a UTF-8 character or
    /// between a CR and its LF.
    fn stream_of(body: &[u8], cuts: &[usize]) -> ChatStream {
        let mut offsets: Vec<usize> = cuts.iter().map(|cut| cut % (body.len() + 1)).collect();
        offsets.extend([0, body.len()]);
        offsets.sort_unstable();
        offsets.dedup();
        let pieces: Vec<Result<Cursor<Vec<u8>>, Infallible>> = offsets
            .windows(2)
            .map(|range| Ok(Cursor::new(body[range[0]..range[1]].to_vec())))
            .collect();
        ChatStream::from_events(SseByteStream::new(futures::stream::iter(pieces)).boxed())
    }

    /// Every event of `stream`, or its first error.
    fn read_all(mut stream: ChatStream) -> Result<Vec<ChatEvent>, ChatError> {
        futures::executor::block_on(async {
            let mut events = Vec::new();
            while let Some(event) = stream.next().await? {
                events.push(event);
            }
            Ok(events)
        })
    }

    /// The SSE body of `payloads`, each with its own line ending, and a
    /// llama-server ping before some of them.
    fn sse_body(payloads: &[String], endings: &[&str], done: bool) -> Vec<u8> {
        let mut body = String::new();
        let done = done.then(|| "[DONE]".to_owned());
        for (index, payload) in payloads.iter().chain(done.as_ref()).enumerate() {
            let end = endings[index % endings.len()];
            if index % 3 == 0 {
                body.extend([": ping", end]);
            }
            body.extend(["data: ", payload.as_str(), end, end]);
        }
        body.into_bytes()
    }

    /// A choice holding `delta`, as llama-server streams it.
    fn chunk(delta: &Value, reason: Option<&str>) -> String {
        json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": reason }] }).to_string()
    }

    /// A well-formed answer: its payloads and the events they must give.
    /// Texts are any Unicode, tool arguments come in several pieces.
    fn answer() -> impl Strategy<Value = (Vec<String>, Vec<ChatEvent>)> {
        let texts = prop::collection::vec((any::<bool>(), any::<String>()), 0..6);
        let calls = prop::collection::vec(
            (
                "[a-z_.]{1,12}",
                prop::collection::vec(any::<String>(), 0..4),
            ),
            0..3,
        );
        let reason = select(vec!["stop", "length", "tool_calls"]);
        (texts, calls, reason).prop_map(|(texts, calls, reason)| {
            let mut payloads = Vec::new();
            let mut events = Vec::new();
            for (reasoning, text) in texts {
                let field = if reasoning {
                    "reasoning_content"
                } else {
                    "content"
                };
                payloads.push(chunk(&json!({ field: text }), None));
                if !text.is_empty() {
                    events.push(if reasoning {
                        ChatEvent::Reasoning(text)
                    } else {
                        ChatEvent::Text(text)
                    });
                }
            }
            let mut tool_calls = Vec::new();
            for (index, (name, pieces)) in calls.into_iter().enumerate() {
                let id = format!("c{index}");
                let first = json!({ "index": index, "id": id, "function": { "name": name } });
                payloads.push(chunk(&json!({ "tool_calls": [first] }), None));
                for piece in &pieces {
                    let next = json!({ "index": index, "function": { "arguments": piece } });
                    payloads.push(chunk(&json!({ "tool_calls": [next] }), None));
                }
                tool_calls.push(RequestedToolCall {
                    id,
                    name,
                    arguments: pieces.concat(),
                });
            }
            let mut last: Value =
                serde_json::from_str(&chunk(&json!({}), Some(reason))).unwrap_or_default();
            last["usage"] = json!({ "prompt_tokens": 3, "completion_tokens": 5 });
            payloads.push(last.to_string());
            events.push(ChatEvent::Finished(ChatFinish {
                reason: finish_reason(reason),
                tool_calls,
                usage: Some(TokenUsage {
                    prompt_tokens: 3,
                    completion_tokens: 5,
                    tokens_per_second: None,
                }),
            }));
            (payloads, events)
        })
    }

    /// A `data:` payload the model or a broken server could send: any
    /// text, or a chunk with odd fields and any tool call index.
    fn odd_payload() -> impl Strategy<Value = String> {
        prop_oneof![
            any::<String>(),
            Just("[DONE]".to_owned()),
            (
                any::<Option<String>>(),
                prop_oneof![0..3_usize, any::<usize>()],
                any::<Option<String>>(),
                any::<Option<String>>(),
            )
                .prop_map(|(content, index, arguments, reason)| {
                    let call = json!({ "index": index, "function": { "arguments": arguments } });
                    chunk(
                        &json!({ "content": content, "tool_calls": [call] }),
                        reason.as_deref(),
                    )
                }),
        ]
    }

    fn line_endings() -> impl Strategy<Value = Vec<&'static str>> {
        prop::collection::vec(select(vec!["\n", "\r\n", "\r"]), 1..4)
    }

    proptest! {
        #[test]
        fn any_cut_of_the_body_gives_the_same_answer(
            (payloads, expected) in answer(),
            endings in line_endings(),
            done in any::<bool>(),
            cuts in prop::collection::vec(any::<usize>(), 0..24),
        ) {
            let body = sse_body(&payloads, &endings, done);
            prop_assert_eq!(read_all(stream_of(&body, &cuts)), Ok(expected));
        }

        #[test]
        fn odd_payloads_end_in_an_error_or_a_finish(
            payloads in prop::collection::vec(odd_payload(), 0..6),
            endings in line_endings(),
            cuts in prop::collection::vec(any::<usize>(), 0..8),
        ) {
            let body = sse_body(&payloads, &endings, false);
            if let Ok(events) = read_all(stream_of(&body, &cuts)) {
                let finished = events
                    .iter()
                    .position(|event| matches!(event, ChatEvent::Finished(_)));
                prop_assert_eq!(finished, events.len().checked_sub(1), "{:?}", events);
            }
        }

        #[test]
        fn any_bytes_end_in_an_error_or_a_finish(
            body in prop::collection::vec(any::<u8>(), 0..512),
            cuts in prop::collection::vec(any::<usize>(), 0..8),
        ) {
            if let Ok(events) = read_all(stream_of(&body, &cuts)) {
                prop_assert!(matches!(events.last(), Some(ChatEvent::Finished(_))), "{:?}", events);
            }
        }
    }

    #[test]
    fn reads_every_finish_reason() {
        assert_eq!(finish_reason("stop"), FinishReason::Stop);
        assert_eq!(finish_reason("tool_calls"), FinishReason::ToolCalls);
        assert_eq!(finish_reason("tool"), FinishReason::ToolCalls);
        assert_eq!(finish_reason("length"), FinishReason::Length);
        assert_eq!(
            finish_reason("content_filter"),
            FinishReason::Other("content_filter".into())
        );
    }
}
