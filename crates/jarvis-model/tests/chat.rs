//! `LlamaClient` against a fake server that answers one request with a
//! scripted HTTP response, sent in small pieces like a real stream.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/logs.rs"]
mod logs;

use std::fmt::Write as _;
use std::time::Duration;

use jarvis_model::LlamaClient;
use jarvis_protocol::{
    ChatError, ChatEvent, ChatFinish, ChatMessage, ChatRequest, FinishReason, ModelEndpoint,
    RequestedToolCall, ToolContent, ToolSpec,
};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// What the fake server received.
#[derive(Debug)]
struct Received {
    head: String,
    body: Value,
}

/// Starts a server that answers one request with `status` and `body`, sent
/// `piece` bytes at a time. Returns the endpoint and what it received.
async fn serve(
    status: &'static str,
    body: String,
    piece: usize,
) -> (ModelEndpoint, oneshot::Receiver<Received>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, received) = oneshot::channel();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let request = read_request(&mut stream).await;
        // The test may not wait for the request.
        sent.send(request).ok();
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n"
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        for chunk in body.as_bytes().chunks(piece) {
            if stream.write_all(chunk).await.is_err() {
                return;
            }
            stream.flush().await.unwrap();
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    });
    let endpoint = ModelEndpoint {
        base_url: format!("http://127.0.0.1:{port}"),
        api_key: Some("k3y".into()),
    };
    (endpoint, received)
}

async fn read_request(stream: &mut TcpStream) -> Received {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 4096];
    loop {
        let read = stream.read(&mut buffer).await.unwrap();
        bytes.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if let Some(end) = text.find("\r\n\r\n") {
            let head = text[..end].to_owned();
            let length: usize = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse().unwrap())
                })
                .unwrap_or(0);
            if bytes.len() >= end + 4 + length {
                let body = serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
                return Received { head, body };
            }
        }
    }
}

/// SSE body made of `data:` lines.
fn sse(chunks: &[Value], done: bool) -> String {
    let mut body = String::from(": ping\n\n");
    for chunk in chunks {
        // Writing to a `String` cannot fail.
        write!(body, "data: {chunk}\n\n").unwrap();
    }
    if done {
        body.push_str("data: [DONE]\n\n");
    }
    body
}

fn delta(delta: Value) -> Value {
    let mut choice = json!({ "index": 0, "finish_reason": null });
    choice["delta"] = delta;
    json!({ "choices": [choice] })
}

fn finish(reason: &str) -> Value {
    json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": reason }] })
}

fn request() -> ChatRequest {
    ChatRequest {
        model: "local".into(),
        messages: vec![ChatMessage::System("Tu es Jarvis.".into())],
        tools: Vec::new(),
        thinking: false,
    }
}

/// Reads the whole stream.
async fn collect(
    endpoint: &ModelEndpoint,
    request: &ChatRequest,
) -> Result<Vec<ChatEvent>, ChatError> {
    let client = LlamaClient::new().unwrap();
    let mut stream = client.chat(endpoint, request).await?;
    let mut events = Vec::new();
    while let Some(event) = stream.next().await? {
        events.push(event);
    }
    Ok(events)
}

fn finished(events: &[ChatEvent]) -> &ChatFinish {
    match events.last() {
        Some(ChatEvent::Finished(finish)) => finish,
        other => panic!("not finished: {other:?}"),
    }
}

#[tokio::test]
async fn sends_the_key_the_conversation_the_tools_and_thinking_off() {
    let (endpoint, received) = serve("200 OK", sse(&[finish("stop")], true), 64).await;
    let request = ChatRequest {
        model: "local".into(),
        messages: vec![
            ChatMessage::System("Tu es Jarvis.".into()),
            ChatMessage::User(vec![
                ToolContent::Text {
                    text: "Que vois-tu ?".into(),
                },
                ToolContent::Image {
                    mime_type: "image/png".into(),
                    data: "iVBOR".into(),
                },
            ]),
            ChatMessage::Assistant {
                text: String::new(),
                tool_calls: vec![RequestedToolCall {
                    id: "c1".into(),
                    name: "files.search".into(),
                    arguments: r#"{"query":"brouillon"}"#.into(),
                }],
            },
            ChatMessage::Tool {
                call_id: "c1".into(),
                text: "brouillon.docx".into(),
            },
        ],
        tools: vec![ToolSpec {
            name: "files.search".into(),
            description: "Search files".into(),
            input_schema: json!({ "type": "object" }),
        }],
        thinking: false,
    };
    collect(&endpoint, &request).await.unwrap();
    let Received { head, body } = received.await.unwrap();

    assert!(head.starts_with("POST /v1/chat/completions "), "{head}");
    assert!(
        head.lines()
            .any(|line| line.eq_ignore_ascii_case("authorization: Bearer k3y")),
        "{head}"
    );
    assert_eq!(body["stream"], true);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert_eq!(body["timings_per_token"], true);
    assert_eq!(body["chat_template_kwargs"]["enable_thinking"], false);
    assert_eq!(body["parallel_tool_calls"], true);
    assert_eq!(body["tools"][0]["type"], "function");
    assert_eq!(body["tools"][0]["function"]["name"], "files.search");
    assert_eq!(
        body["tools"][0]["function"]["parameters"],
        json!({ "type": "object" })
    );

    let messages = &body["messages"];
    assert_eq!(
        messages[0],
        json!({ "role": "system", "content": "Tu es Jarvis." })
    );
    assert_eq!(
        messages[1]["content"][0],
        json!({ "type": "text", "text": "Que vois-tu ?" })
    );
    assert_eq!(
        messages[1]["content"][1]["image_url"]["url"],
        "data:image/png;base64,iVBOR"
    );
    assert_eq!(messages[2]["tool_calls"][0]["id"], "c1");
    assert_eq!(
        messages[2]["tool_calls"][0]["function"]["arguments"],
        r#"{"query":"brouillon"}"#
    );
    assert_eq!(
        messages[3],
        json!({ "role": "tool", "tool_call_id": "c1", "content": "brouillon.docx" })
    );
}

#[tokio::test]
async fn without_tools_sends_neither_tools_nor_parallel_calls() {
    let (endpoint, received) = serve("200 OK", sse(&[finish("stop")], true), 64).await;
    let mut request = request();
    request.thinking = true;
    collect(&endpoint, &request).await.unwrap();
    let body = received.await.unwrap().body;
    assert!(body.get("tools").is_none());
    assert!(body.get("parallel_tool_calls").is_none());
    assert_eq!(body["chat_template_kwargs"]["enable_thinking"], true);
}

#[tokio::test]
async fn streams_text_and_thinking_then_usage_and_speed() {
    let chunks = [
        delta(json!({ "reasoning_content": "Hmm." })),
        delta(json!({ "content": "Bonjour" })),
        delta(json!({ "content": ", ça va ?" })),
        finish("stop"),
        json!({
            "choices": [],
            "usage": { "prompt_tokens": 120, "completion_tokens": 9, "total_tokens": 129 },
            "timings": { "predicted_per_second": 42.5, "prompt_n": 120 }
        }),
    ];
    // 5-byte pieces: lines and "ç" are cut across reads.
    let (endpoint, _) = serve("200 OK", sse(&chunks, true), 5).await;
    let events = collect(&endpoint, &request()).await.unwrap();

    assert_eq!(events[0], ChatEvent::Reasoning("Hmm.".into()));
    assert_eq!(events[1], ChatEvent::Text("Bonjour".into()));
    assert_eq!(events[2], ChatEvent::Text(", ça va ?".into()));
    let finish = finished(&events);
    assert_eq!(finish.reason, FinishReason::Stop);
    assert_eq!(finish.tool_calls, []);
    let usage = finish.usage.unwrap();
    assert_eq!((usage.prompt_tokens, usage.completion_tokens), (120, 9));
    assert_eq!(usage.tokens_per_second, Some(42.5));
}

#[tokio::test]
async fn a_chunk_timed_while_writing_gives_the_live_speed() {
    let timed = |text: &str, speed: f64| {
        let mut chunk = delta(json!({ "content": text }));
        chunk["timings"] = json!({ "predicted_per_second": speed });
        chunk
    };
    let chunks = [
        // llama-server's first token: it has no speed yet.
        timed("Il", 0.0),
        timed(" pleut", 31.5),
        // The same whole number: nothing new to show.
        timed(" fort", 31.8),
        timed(" ici", 33.0),
        finish("stop"),
        json!({
            "choices": [],
            "usage": { "prompt_tokens": 12, "completion_tokens": 2, "total_tokens": 14 },
            "timings": { "predicted_per_second": 30.0 }
        }),
    ];
    let (endpoint, _) = serve("200 OK", sse(&chunks, true), 64).await;
    let events = collect(&endpoint, &request()).await.unwrap();

    assert_eq!(
        events[..6],
        [
            ChatEvent::Text("Il".into()),
            ChatEvent::Text(" pleut".into()),
            ChatEvent::Speed(31.5),
            ChatEvent::Text(" fort".into()),
            ChatEvent::Text(" ici".into()),
            ChatEvent::Speed(33.0),
        ]
    );
    assert_eq!(events.len(), 7, "the final speed is in `Finished` only");
    let usage = finished(&events).usage.unwrap();
    assert_eq!(usage.tokens_per_second, Some(30.0));
}

#[tokio::test]
async fn rebuilds_tool_calls_from_their_pieces() {
    let chunks = [
        delta(json!({ "tool_calls": [
            { "index": 0, "id": "a", "type": "function", "function": { "name": "files.", "arguments": "" } }
        ]})),
        delta(json!({ "tool_calls": [
            { "index": 0, "function": { "name": "delete", "arguments": "{\"path\":" } },
            { "index": 1, "id": "b", "function": { "name": "mail.send", "arguments": "{}" } }
        ]})),
        delta(json!({ "tool_calls": [
            { "index": 0, "function": { "arguments": "\"C:\\\\x\"}" } }
        ]})),
        finish("tool_calls"),
    ];
    let (endpoint, _) = serve("200 OK", sse(&chunks, true), 64).await;
    let events = collect(&endpoint, &request()).await.unwrap();
    let finish = finished(&events);

    assert_eq!(finish.reason, FinishReason::ToolCalls);
    assert_eq!(
        finish.tool_calls,
        [
            RequestedToolCall {
                id: "a".into(),
                name: "files.delete".into(),
                arguments: r#"{"path":"C:\\x"}"#.into(),
            },
            RequestedToolCall {
                id: "b".into(),
                name: "mail.send".into(),
                arguments: "{}".into(),
            },
        ]
    );
}

#[tokio::test]
async fn makes_up_a_missing_call_id() {
    let chunks = [
        delta(
            json!({ "tool_calls": [{ "index": 0, "function": { "name": "x", "arguments": "{}" } }] }),
        ),
        finish("tool"),
    ];
    let (endpoint, _) = serve("200 OK", sse(&chunks, true), 64).await;
    let events = collect(&endpoint, &request()).await.unwrap();
    let finish = finished(&events);
    assert_eq!(finish.reason, FinishReason::ToolCalls);
    assert_eq!(finish.tool_calls[0].id, "call_0");
}

#[tokio::test]
async fn refuses_a_tool_call_index_that_skips_a_call() {
    let chunks = [delta(
        json!({ "tool_calls": [{ "index": 4_000_000_000_u64, "function": { "name": "x" } }] }),
    )];
    let (endpoint, _) = serve("200 OK", sse(&chunks, true), 64).await;
    let error = collect(&endpoint, &request()).await.unwrap_err();
    assert!(matches!(error, ChatError::Protocol(_)), "{error}");
}

#[tokio::test]
async fn a_close_after_the_finish_is_fine_before_it_an_error() {
    let (endpoint, _) = serve("200 OK", sse(&[finish("stop")], false), 64).await;
    let events = collect(&endpoint, &request()).await.unwrap();
    assert_eq!(finished(&events).reason, FinishReason::Stop);

    let cut = [delta(json!({ "content": "Bonj" }))];
    let (endpoint, _) = serve("200 OK", sse(&cut, false), 64).await;
    let error = collect(&endpoint, &request()).await.unwrap_err();
    assert!(matches!(error, ChatError::Protocol(_)), "{error}");
}

#[tokio::test]
async fn an_event_on_several_data_lines_is_one_chunk() {
    // SSE joins the `data:` lines of one event with a line feed (WHATWG
    // spec, « interpreting an event stream »): a JSON chunk may span them.
    let body = "data: {\"choices\": [{\"index\": 0,\n\
                data: \"delta\": {\"content\": \"Bonjour\"}, \"finish_reason\": \"stop\"}]}\n\n";
    let (endpoint, _) = serve("200 OK", body.into(), 7).await;
    let events = collect(&endpoint, &request()).await.unwrap();
    assert_eq!(events[0], ChatEvent::Text("Bonjour".into()));
    assert_eq!(finished(&events).reason, FinishReason::Stop);
}

#[tokio::test]
async fn reads_lines_ended_by_a_carriage_return() {
    // CR alone, LF alone and CRLF all end a line (WHATWG spec).
    let chunks = [delta(json!({ "content": "Bonjour" })), finish("stop")];
    let body = sse(&chunks, true).replace('\n', "\r");
    let (endpoint, _) = serve("200 OK", body, 5).await;
    let events = collect(&endpoint, &request()).await.unwrap();
    assert_eq!(events[0], ChatEvent::Text("Bonjour".into()));
    assert_eq!(finished(&events).reason, FinishReason::Stop);
}

#[tokio::test]
async fn refuses_a_chunk_that_is_not_json() {
    let (endpoint, _) = serve("200 OK", "data: {oops\n\n".into(), 64).await;
    let error = collect(&endpoint, &request()).await.unwrap_err();
    assert!(matches!(error, ChatError::Protocol(_)), "{error}");
}

#[tokio::test]
async fn reports_a_refused_key_and_other_errors() {
    let refused =
        r#"{"error":{"code":401,"message":"Invalid API Key","type":"authentication_error"}}"#;
    let (endpoint, _) = serve("401 Unauthorized", refused.into(), 64).await;
    assert_eq!(
        collect(&endpoint, &request()).await.unwrap_err(),
        ChatError::Unauthorized
    );

    let failed = r#"{"error":{"code":500,"message":"the request exceeds the context","type":"server_error"}}"#;
    let (endpoint, _) = serve("500 Internal Server Error", failed.into(), 64).await;
    assert_eq!(
        collect(&endpoint, &request()).await.unwrap_err(),
        ChatError::Status {
            status: 500,
            message: "the request exceeds the context".into(),
        }
    );
}

#[tokio::test]
async fn dropping_the_stream_closes_the_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = ModelEndpoint {
        base_url: format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()),
        api_key: None,
    };
    let (closed, was_closed) = oneshot::channel();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_request(&mut stream).await;
        let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n";
        stream.write_all(head.as_bytes()).await.unwrap();
        let first = format!("data: {}\n\n", delta(json!({ "content": "Bon" })));
        stream.write_all(first.as_bytes()).await.unwrap();
        // The client hangs up: the next read sees the end of the stream.
        let mut buffer = [0_u8; 64];
        // The test may have its answer already.
        closed
            .send(stream.read(&mut buffer).await.map(|read| read == 0))
            .ok();
    });

    let client = LlamaClient::new().unwrap();
    let mut stream = client.chat(&endpoint, &request()).await.unwrap();
    assert_eq!(
        stream.next().await.unwrap(),
        Some(ChatEvent::Text("Bon".into()))
    );
    drop(stream);

    let closed = tokio::time::timeout(Duration::from_secs(2), was_closed)
        .await
        .expect("the connection stayed open")
        .unwrap();
    assert!(matches!(closed, Ok(true) | Err(_)), "{closed:?}");
}

#[tokio::test]
async fn logs_hold_neither_the_key_nor_the_conversation() {
    const KEY: &str = "MARKER-api-key-9b1d";
    const FILE_CONTENT: &str = "MARKER-file-content-44e0";
    const ANSWER: &str = "MARKER-answer-0c5a";
    // Every line of every crate, the HTTP client's included, at trace level.
    let (captured, _guard) = logs::Captured::start();
    let body = sse(&[delta(json!({ "content": ANSWER })), finish("stop")], true);
    let (mut endpoint, received) = serve("200 OK", body, 16).await;
    endpoint.api_key = Some(KEY.into());
    let mut request = request();
    request.messages.push(ChatMessage::Tool {
        call_id: "c1".into(),
        text: FILE_CONTENT.into(),
    });
    let events = collect(&endpoint, &request).await.unwrap();
    // The values did travel, so the check below means something.
    assert!(received.await.unwrap().head.contains(KEY));
    assert!(
        events.contains(&ChatEvent::Text(ANSWER.into())),
        "{events:?}"
    );

    let text = captured.text();
    assert!(!text.is_empty(), "nothing was logged");
    for marker in [KEY, FILE_CONTENT, ANSWER] {
        assert!(!text.contains(marker), "{marker} logged: {text}");
    }
}
