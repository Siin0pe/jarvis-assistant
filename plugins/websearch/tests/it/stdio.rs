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

const WIKIPEDIA: &str = r#"{"query":{"search":[{"title":"Fromage","snippet":"Le <span class=\"searchmatch\">fromage</span> est un aliment."}]}}"#;

/// The server, its two endpoints on `server`.
async fn start(server: &FakeServer) -> Box<dyn McpSession> {
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "websearch".to_owned(),
        command: env!("CARGO_BIN_EXE_jarvis-websearch").to_owned(),
        args: vec![
            "--search-url".to_owned(),
            server.url("/html/"),
            "--fallback-url".to_owned(),
            server.url("/w/api.php"),
        ],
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
        json!({ "query": "fromage qui pue" }),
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
async fn a_blocked_search_gives_wikipedia_s_results_with_the_cause_and_the_link() {
    let server = FakeServer::start(|request| {
        if request.path.starts_with("/w/api.php") {
            Response::html(WIKIPEDIA).typed("application/json")
        } else {
            Response::status(202).typed("text/html")
        }
    })
    .await;
    let session = start(&server).await;
    let found = run(
        session.as_ref(),
        "websearch.search",
        json!({ "query": "fromage" }),
    )
    .await;
    assert_eq!(found.outcome, ToolOutcome::Done);
    assert_eq!(
        text(&found),
        format!(
            "DuckDuckGo takes the searches of this connection for automated traffic after several in a row and refuses them for a while, so these results come from Wikipedia.\n\nSearch results from Wikipedia for \"fromage\":\n\n1. Fromage\n   {}\n   Le fromage est un aliment.\n\nThese are addresses, not the answer. If the snippets above do not state it, call websearch.read on one of them now, then answer with what the page says.",
            server.url("/wiki/Fromage")
        )
    );
    assert_browser_link(&found, "fromage", Lang::Fr);
    session.stop().await;
}

#[tokio::test]
async fn an_english_search_sends_english_accept_language_and_browser_link() {
    let server = FakeServer::start(|request| {
        if request.path.starts_with("/w/api.php") {
            Response::html(WIKIPEDIA).typed("application/json")
        } else {
            Response::status(202)
                .typed("text/html")
                .with_body(CHALLENGE)
        }
    })
    .await;
    let session = start(&server).await;
    let found = run_in(
        session.as_ref(),
        Lang::En,
        "websearch.search",
        json!({ "query": "rust book" }),
    )
    .await;
    assert_eq!(found.outcome, ToolOutcome::Done);
    assert!(
        text(&found).contains("Search results from Wikipedia for \"rust book\""),
        "{found:?}"
    );
    assert_browser_link(&found, "rust book", Lang::En);

    let requests = server.requests();
    assert_eq!(
        requests[0]
            .headers
            .get("accept-language")
            .map(String::as_str),
        Some("en-US,en;q=0.9")
    );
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
