//! A fake llama-server HTTP endpoint for one chat request, and the helpers
//! that build its answers. Shared by the chat test files through `#[path]`.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
#![allow(
    dead_code,
    reason = "each test file uses a different part of the support"
)]

use std::fmt::Write as _;
use std::time::Duration;

use jarvis_model::LlamaClient;
use jarvis_protocol::{ChatError, ChatEvent, ChatFinish, ChatMessage, ChatRequest, ModelEndpoint};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// What the fake server received.
#[derive(Debug)]
pub(crate) struct Received {
    pub(crate) head: String,
    pub(crate) body: Value,
}

/// Starts a server that answers one request with `status` and `body`, sent
/// `piece` bytes at a time. Returns the endpoint and what it received.
pub(crate) async fn serve(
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

pub(crate) async fn read_request(stream: &mut TcpStream) -> Received {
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
pub(crate) fn sse(chunks: &[Value], done: bool) -> String {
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

pub(crate) fn delta(delta: Value) -> Value {
    let mut choice = json!({ "index": 0, "finish_reason": null });
    choice["delta"] = delta;
    json!({ "choices": [choice] })
}

pub(crate) fn finish(reason: &str) -> Value {
    json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": reason }] })
}

pub(crate) fn request() -> ChatRequest {
    ChatRequest {
        model: "local".into(),
        messages: vec![ChatMessage::System("Tu es Jarvis.".into())],
        tools: Vec::new(),
        thinking: jarvis_protocol::Thinking::Off,
        tool_choice: jarvis_protocol::ToolChoice::Free,
    }
}

/// Reads the whole stream.
pub(crate) async fn collect(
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

pub(crate) fn finished(events: &[ChatEvent]) -> &ChatFinish {
    match events.last() {
        Some(ChatEvent::Finished(finish)) => finish,
        other => panic!("not finished: {other:?}"),
    }
}
