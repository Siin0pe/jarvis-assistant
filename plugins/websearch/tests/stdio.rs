//! The web search server as the core starts it: a real child process over
//! stdio, against a fake search engine (JAR-24).

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
#![allow(
    dead_code,
    reason = "this test uses a different part of the fake server"
)]

#[path = "support/http.rs"]
mod http;

use std::time::Duration;

use http::{FakeServer, Response};
use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    McpLauncher, McpServerSpec, McpSession, PluginId, ToolCall, ToolCallId, ToolContent,
    ToolOutcome, ToolResult, TurnId,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

const RESULTS: &str = r#"<html><body>
<div class="result">
  <h2><a class="result__a" href="https://doc.rust-lang.org/book/">The Rust Book</a></h2>
  <div class="result__snippet">The official Rust book.</div>
</div>
</body></html>"#;

const CHALLENGE: &str = r#"<html><body>
<form id="challenge-form" action="//duckduckgo.com/anomaly.js"></form>
</body></html>"#;

async fn start(endpoint: &str) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "websearch".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-websearch").to_owned(),
        args: vec!["--search-url".to_owned(), endpoint.to_owned()],
        env: Vec::new(),
    };
    timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new("jarvis.websearch"), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the web search server starts")
}

fn call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: PluginId::new("jarvis.websearch"),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

async fn run(session: &dyn McpSession, tool: &str, arguments: Value) -> ToolResult {
    timeout(
        WAIT,
        session.call(
            &TurnId::new("t-24"),
            &call(tool, arguments),
            CancellationToken::new(),
        ),
    )
    .await
    .expect("the call took too long")
}

fn text(result: &ToolResult) -> &str {
    match result.content.first() {
        Some(ToolContent::Text { text }) => text,
        other => panic!("no text in {other:?}"),
    }
}

#[tokio::test]
async fn a_search_reaches_the_model_with_its_results() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let session = start(&server.url("/html/")).await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, ["websearch.search", "websearch.read"]);
    let schema = &session.tools()[0].input_schema;
    assert_eq!(schema["required"], json!(["query"]));
    assert_eq!(schema["additionalProperties"], json!(false));

    let found = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "rust book" }),
    )
    .await;
    assert_eq!(found.outcome, ToolOutcome::Done);
    assert_eq!(
        text(&found),
        "Search results from DuckDuckGo for \"rust book\":\n\n1. The Rust Book\n   https://doc.rust-lang.org/book/\n   The official Rust book."
    );
    assert_eq!(found.content.len(), 1);
    session.stop().await;
}

#[tokio::test]
async fn a_blocked_search_gives_text_and_a_link_to_open_in_the_browser() {
    let server = FakeServer::start(|_request| {
        Response::status(202)
            .typed("text/html")
            .with_body(CHALLENGE)
    })
    .await;
    let session = start(&server.url("/html/")).await;
    let blocked = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "fromage qui pue" }),
    )
    .await;
    assert_eq!(blocked.outcome, ToolOutcome::Done);
    assert_eq!(blocked.content.len(), 2);
    assert!(
        text(&blocked).contains("Open this search in the browser"),
        "{blocked:?}"
    );
    let Some(ToolContent::ResourceLink { uri, title, .. }) = blocked.content.get(1) else {
        panic!("no link in {blocked:?}");
    };
    let url = url::Url::parse(uri).expect("a valid address");
    assert_eq!(url.host_str(), Some("duckduckgo.com"));
    let query: std::collections::HashMap<String, String> = url.query_pairs().into_owned().collect();
    assert_eq!(query.get("q").map(String::as_str), Some("fromage qui pue"));
    assert!(
        title
            .as_deref()
            .is_some_and(|title| title.contains("fromage qui pue"))
    );
    session.stop().await;
}
