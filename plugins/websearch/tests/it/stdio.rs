//! The web search server as the core starts it: a real child process over
//! stdio, against a fake search engine.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::http::{FakeServer, Response};

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    Lang, McpLauncher, McpServerSpec, McpSession, PluginId, ToolCall, ToolCallId, ToolContent,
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

/// The server, its search endpoint on `server`.
async fn start(server: &FakeServer) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "websearch".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-websearch").to_owned(),
        args: vec!["--search-url".to_owned(), server.url("/html/")],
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
    run_in(session, Lang::Fr, tool, arguments).await
}

async fn run_in(session: &dyn McpSession, lang: Lang, tool: &str, arguments: Value) -> ToolResult {
    timeout(
        WAIT,
        session.call(
            &TurnId::new("t-24"),
            lang,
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
    let session = start(&server).await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["websearch.search", "websearch.read", "websearch.query_api"]
    );
    let schema = &session.tools()[0].input_schema;
    assert_eq!(schema["required"], json!(["query", "language"]));
    assert_eq!(schema["additionalProperties"], json!(false));

    let found = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "rust book", "language": "fr" }),
    )
    .await;
    assert_eq!(found.outcome, ToolOutcome::Done);
    assert_eq!(
        text(&found),
        "Search results from DuckDuckGo for \"rust book\":\n\n1. The Rust Book\n   https://doc.rust-lang.org/book/\n   The official Rust book.\n\nThese are addresses, not the answer. If the snippets above do not state it, call websearch.read on one of them now, then answer with what the page says."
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
    let session = start(&server).await;
    let blocked = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "fromage qui pue", "language": "fr" }),
    )
    .await;
    assert_eq!(blocked.outcome, ToolOutcome::Done);
    assert_eq!(blocked.content.len(), 2);
    assert!(
        text(&blocked).contains("Open this search in the browser"),
        "{blocked:?}"
    );
    assert!(
        text(&blocked)
            .contains("DuckDuckGo takes the searches of this connection for automated traffic"),
        "{blocked:?}"
    );
    assert_browser_link(&blocked, "fromage qui pue", Lang::Fr);
    session.stop().await;
}

#[tokio::test]
async fn the_language_given_by_the_model_sets_accept_language_and_browser_link() {
    let server = FakeServer::start(|_request| {
        Response::status(202)
            .typed("text/html")
            .with_body(CHALLENGE)
    })
    .await;
    let session = start(&server).await;
    // The request's metadata says French; the call's language is the one used.
    let found = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "rust book", "language": "en" }),
    )
    .await;
    assert_eq!(found.outcome, ToolOutcome::Done);
    assert_browser_link(&found, "rust book", Lang::En);

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0]
            .headers
            .get("accept-language")
            .map(String::as_str),
        Some("en-US,en;q=0.9")
    );
    session.stop().await;
}

#[tokio::test]
async fn a_search_without_a_language_is_refused_before_any_request() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let session = start(&server).await;
    let refused = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "rust book" }),
    )
    .await;
    assert_eq!(refused.outcome, ToolOutcome::Failed, "{refused:?}");
    assert!(text(&refused).contains("language"), "{refused:?}");
    assert_eq!(server.requests().len(), 0);
    session.stop().await;
}

/// The second block of `result` opens `query` on `DuckDuckGo` in the browser,
/// with its title and description in `lang`.
fn assert_browser_link(result: &ToolResult, query: &str, lang: Lang) {
    assert_eq!(result.content.len(), 2, "{result:?}");
    let Some(ToolContent::ResourceLink {
        uri,
        title,
        description,
        ..
    }) = result.content.get(1)
    else {
        panic!("no link in {result:?}");
    };
    let url = url::Url::parse(uri).expect("a valid address");
    assert_eq!(url.host_str(), Some("duckduckgo.com"));
    let pairs: std::collections::HashMap<String, String> = url.query_pairs().into_owned().collect();
    assert_eq!(pairs.get("q").map(String::as_str), Some(query));
    let (expected_title, expected_description) = match lang {
        Lang::Fr => (
            format!("Rechercher « {query} » sur le web"),
            "Ouvrir cette recherche dans le navigateur",
        ),
        Lang::En => (
            format!("Search the web for \"{query}\""),
            "Open this search in the browser",
        ),
    };
    assert_eq!(title.as_deref(), Some(expected_title.as_str()));
    assert_eq!(description.as_deref(), Some(expected_description));
}
