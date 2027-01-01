//! The stream's reading rules, without a server: cuts in the body, odd
//! payloads, truncated answers, and the pieces it gathers.

use std::convert::Infallible;
use std::io::Cursor;
use std::time::Duration;

use proptest::prelude::{
    Just, Strategy, any, prop, prop_assert, prop_assert_eq, prop_oneof, proptest,
};
use proptest::sample::select;
use serde_json::{Value, json};
use sse_stream::SseByteStream;
use tokio::time::Instant;

use super::{
    ChatError, ChatEvent, ChatFinish, ChatStream, FinishReason, RequestedToolCall, StreamExt,
    TokenUsage, finish_reason,
};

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

/// A stream whose body fails after its bytes: an I/O error, not a payload.
fn broken_stream(error: std::io::Error) -> ChatStream {
    let pieces: Vec<Result<Cursor<Vec<u8>>, std::io::Error>> = vec![Err(error)];
    ChatStream::from_events(SseByteStream::new(futures::stream::iter(pieces)).boxed())
}

/// Every event of `stream`, or its first error.
fn drain(stream: &mut ChatStream) -> Result<Vec<ChatEvent>, ChatError> {
    block_on(async {
        let mut events = Vec::new();
        while let Some(event) = stream.next().await? {
            events.push(event);
        }
        Ok(events)
    })
}

/// Runs `future` with the timer the silence limit needs.
fn block_on<T>(future: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap_or_else(|err| panic!("cannot build a runtime with timers: {err}"));
    runtime.block_on(future)
}

/// Every event of `stream`, or its first error.
fn read_all(mut stream: ChatStream) -> Result<Vec<ChatEvent>, ChatError> {
    drain(&mut stream)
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

#[test]
fn an_event_without_data_says_nothing() {
    // A bare `event:` line carries no payload: llama-server's pings look
    // like that, and reading an empty payload would fail.
    let body = b"event: ping\n\ndata: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Bonjour\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
    let events = read_all(stream_of(body, &[])).unwrap();
    assert_eq!(
        events,
        [
            ChatEvent::Text("Bonjour".into()),
            ChatEvent::Finished(ChatFinish {
                reason: FinishReason::Stop,
                tool_calls: Vec::new(),
                usage: None,
            }),
        ]
    );
}

#[test]
fn a_body_error_is_a_connection_error() {
    let error = read_all(broken_stream(std::io::Error::other("the connection broke"))).unwrap_err();
    assert!(matches!(error, ChatError::Connection(_)), "{error}");
}

/// The answer llama-server cuts with `error` after some text.
fn cut_by(error: &Value) -> Result<Vec<ChatEvent>, ChatError> {
    let payloads = [
        chunk(&json!({ "content": "Bonj" }), None),
        json!({ "error": error }).to_string(),
    ];
    read_all(stream_of(&sse_body(&payloads, &["\n"], false), &[]))
}

#[test]
fn a_full_context_inside_the_stream_is_said_full() {
    for (code, kind, message) in [
        (
            400,
            "exceed_context_size_error",
            "request (9 tokens) exceeds the available context size (8 tokens), try increasing it",
        ),
        (500, "server_error", "Context size has been exceeded."),
    ] {
        assert_eq!(
            cut_by(&json!({ "code": code, "message": message, "type": kind })),
            Err(ChatError::ContextFull(message.to_owned()))
        );
    }
}

#[test]
fn another_error_inside_the_stream_keeps_the_servers_message() {
    let error = json!({ "code": 503, "message": "Compute error.", "type": "unavailable_error" });
    assert_eq!(
        cut_by(&error),
        Err(ChatError::Status {
            status: 503,
            message: "Compute error.".into(),
        })
    );
    assert_eq!(
        cut_by(&json!({ "message": "Compute error." })),
        Err(ChatError::Status {
            status: 500,
            message: "Compute error.".into(),
        })
    );
}

#[test]
fn a_finished_stream_answers_none_again() {
    let payloads = [chunk(&json!({ "content": "Bonjour" }), Some("stop"))];
    let mut stream = stream_of(&sse_body(&payloads, &["\n"], true), &[]);
    assert_eq!(drain(&mut stream).unwrap().len(), 2);
    assert_eq!(block_on(stream.next()).unwrap(), None);
}

#[test]
fn every_choice_of_a_chunk_is_read() {
    let payload = json!({ "choices": [
        { "index": 0, "delta": { "content": "a" }, "finish_reason": null },
        { "index": 1, "delta": { "content": "b" }, "finish_reason": null },
    ] })
    .to_string();
    let events = read_all(stream_of(&sse_body(&[payload], &["\n"], true), &[])).unwrap();
    assert_eq!(
        events[..2],
        [ChatEvent::Text("a".into()), ChatEvent::Text("b".into())]
    );
}

#[test]
fn no_finish_reason_means_stop_or_tool_calls() {
    let empty = read_all(stream_of(&sse_body(&[], &["\n"], true), &[])).unwrap();
    let ChatEvent::Finished(finish) = empty.last().unwrap() else {
        panic!("not finished: {empty:?}");
    };
    assert_eq!(finish.reason, FinishReason::Stop);

    let piece = chunk(
        &json!({ "tool_calls": [{ "index": 0, "id": "a", "function": { "name": "x" } }] }),
        None,
    );
    let called = read_all(stream_of(&sse_body(&[piece], &["\n"], true), &[])).unwrap();
    let ChatEvent::Finished(finish) = called.last().unwrap() else {
        panic!("not finished: {called:?}");
    };
    assert_eq!(finish.reason, FinishReason::ToolCalls, "{called:?}");
}

#[test]
fn a_later_id_replaces_the_one_announced_first() {
    let first = chunk(
        &json!({ "tool_calls": [
            { "index": 0, "id": "first", "function": { "name": "x" } }
        ] }),
        None,
    );
    let second = chunk(
        &json!({ "tool_calls": [{ "index": 0, "id": "second" }] }),
        None,
    );
    let events = read_all(stream_of(&sse_body(&[first, second], &["\n"], true), &[])).unwrap();
    let ChatEvent::Finished(finish) = events.last().unwrap() else {
        panic!("not finished: {events:?}");
    };
    assert_eq!(finish.tool_calls.len(), 1, "{events:?}");
    assert_eq!(finish.tool_calls[0].id, "second", "{events:?}");
}

#[test]
fn a_usage_from_an_earlier_chunk_reaches_the_finish() {
    let usage = json!({
        "choices": [],
        "usage": { "prompt_tokens": 7, "completion_tokens": 3 },
    })
    .to_string();
    let last = chunk(&json!({}), Some("stop"));
    let events = read_all(stream_of(&sse_body(&[usage, last], &["\n"], true), &[])).unwrap();
    let ChatEvent::Finished(finish) = events.last().unwrap() else {
        panic!("not finished: {events:?}");
    };
    assert_eq!(
        finish.usage,
        Some(TokenUsage {
            prompt_tokens: 7,
            completion_tokens: 3,
            tokens_per_second: None,
        })
    );
}

#[test]
fn timings_from_an_earlier_chunk_reach_the_final_usage() {
    let timed = json!({
        "choices": [{ "index": 0, "delta": { "content": "x" }, "finish_reason": null }],
        "timings": { "predicted_per_second": 20.0 },
    })
    .to_string();
    let usage = json!({
        "choices": [],
        "usage": { "prompt_tokens": 1, "completion_tokens": 1 },
    })
    .to_string();
    let events = read_all(stream_of(&sse_body(&[timed, usage], &["\n"], true), &[])).unwrap();
    let ChatEvent::Finished(finish) = events.last().unwrap() else {
        panic!("not finished: {events:?}");
    };
    assert_eq!(
        finish.usage.unwrap().tokens_per_second,
        Some(20.0),
        "{events:?}"
    );
}

/// A stream that gives each piece of `body` after its wait, then stays open
/// and only pings, every 30 s as llama-server does by default.
fn paced_stream(body: Vec<(Duration, String)>) -> ChatStream {
    let pings = futures::stream::repeat((Duration::from_secs(30), ":\n\n".to_owned()));
    let pieces = futures::stream::iter(body)
        .chain(pings)
        .then(|(wait, piece)| async move {
            tokio::time::sleep(wait).await;
            Ok::<_, Infallible>(Cursor::new(piece.into_bytes()))
        });
    ChatStream::from_events(SseByteStream::new(pieces.boxed()).boxed())
}

#[tokio::test(start_paused = true)]
async fn a_slow_answer_is_never_cut() {
    let wait = Duration::from_secs(599);
    let progress = json!({
        "choices": [{ "index": 0, "delta": { "role": "assistant", "content": null },
            "finish_reason": null }],
        "prompt_progress": { "total": 4096, "cache": 0, "processed": 2048, "time_ms": 599_000 },
    });
    let text = chunk(&json!({ "content": "Oui" }), None);
    let end = chunk(&json!({}), Some("stop"));
    let mut stream = paced_stream(
        [
            progress.to_string(),
            progress.to_string(),
            text,
            end,
            "[DONE]".to_owned(),
        ]
        .into_iter()
        .map(|payload| (wait, format!("data: {payload}\n\n")))
        .collect(),
    );
    assert_eq!(stream.next().await, Ok(Some(ChatEvent::Text("Oui".into()))));
    // The reader's own time between two events is not the server's silence.
    tokio::time::sleep(Duration::from_hours(1)).await;
    assert!(matches!(
        stream.next().await,
        Ok(Some(ChatEvent::Finished(_)))
    ));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_only_pings_ends_in_an_error() {
    let text = chunk(&json!({ "content": "Bon" }), None);
    let mut stream = paced_stream(vec![(Duration::ZERO, format!("data: {text}\n\n"))]);
    assert_eq!(stream.next().await, Ok(Some(ChatEvent::Text("Bon".into()))));
    let asked = Instant::now();
    let error = tokio::time::timeout(Duration::from_mins(20), stream.next())
        .await
        .expect("still waiting on a silent server")
        .unwrap_err();
    assert_eq!(
        error,
        ChatError::Connection("the model server gave nothing for 600 s".into())
    );
    assert!(asked.elapsed() >= Duration::from_mins(10), "cut too early");
}
