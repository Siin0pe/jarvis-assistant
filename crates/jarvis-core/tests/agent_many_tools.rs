//! A request always fits the model's context, whatever the tools: a
//! connection with many tools is left out rather than sent past the context,
//! a tool set to « Jamais » is never offered, and a request that cannot fit
//! is never sent.

#![expect(
    clippy::expect_used,
    reason = "the shared test doubles outside #[test] functions expect their fixtures"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status, tool_names};
use jarvis_core::RegisteredTool;
use jarvis_protocol::{ChatMessage, ChatRequest, PluginId, ToolContent, ToolSpec, TurnStatus};
use serde_json::json;

/// The standard profile's context (§6.3).
const CONTEXT_TOKENS: usize = 32_768;

/// One token per 3 bytes of UTF-8, the estimate the core uses.
fn estimated(text: &str) -> usize {
    text.len().div_ceil(3)
}

/// The estimated tokens of a request, its tools' definitions included.
fn sent_tokens(request: &ChatRequest) -> usize {
    let messages: usize = request
        .messages
        .iter()
        .map(|message| match message {
            ChatMessage::System(text) | ChatMessage::Tool { text, .. } => estimated(text),
            ChatMessage::User(parts) => parts
                .iter()
                .map(|part| match part {
                    ToolContent::Text { text } => estimated(text),
                    ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => 2_048,
                })
                .sum(),
            ChatMessage::Assistant { text, tool_calls } => {
                estimated(text)
                    + tool_calls
                        .iter()
                        .map(|call| estimated(&call.name) + estimated(&call.arguments))
                        .sum::<usize>()
            }
        })
        .sum();
    let tools: usize = request
        .tools
        .iter()
        .map(|tool| {
            estimated(&tool.name)
                + estimated(&tool.description)
                + estimated(&tool.input_schema.to_string())
        })
        .sum();
    messages + tools
}

/// A connection's tool as an online service lists it: a long description and
/// a schema of several arguments, about 500 tokens.
fn connection_tool(n: usize) -> RegisteredTool {
    RegisteredTool {
        plugin_id: PluginId::new("connection.linear"),
        spec: ToolSpec {
            name: format!("linear_tool_{n}"),
            description: format!(
                "Tool {n}. {}",
                "Lists, creates or updates items. ".repeat(30)
            ),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The item's identifier, or its key." },
                    "query": { "type": "string", "description": "Text to search in titles and descriptions." },
                    "limit": { "type": "integer", "description": "How many items at most." },
                    "cursor": { "type": "string", "description": "Where the previous page ended." },
                },
            }),
        },
    }
}

/// `files.read`, then a connection of `count` tools.
fn with_connection(count: usize) -> Arc<FakeTools> {
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns("le contenu"))]);
    {
        let mut listed = tools.tools.lock();
        for n in 0..count {
            listed.push((connection_tool(n), returns("ok")));
        }
    }
    tools
}

#[tokio::test]
async fn a_connection_with_a_hundred_tools_leaves_every_request_under_the_context() {
    let tools = with_connection(100);
    let model = fakes::model(vec![
        calls(&[("files.read", r#"{"path":"notes.txt"}"#)]),
        says(&["C'est lu."]),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("lis mes notes", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["files.read"]);
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        let sent = sent_tokens(request);
        assert!(sent <= CONTEXT_TOKENS, "{sent} tokens");
        let names = tool_names(request);
        assert!(names.contains(&"files.read"), "{names:?}");
        assert!(!names.contains(&"linear_tool_0"), "{names:?}");
    }
}

#[tokio::test]
async fn a_connection_that_fits_is_sent_whole() {
    let tools = with_connection(10);
    let model = fakes::model(vec![says(&["Bonjour."])]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("bonjour", vec![])).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    let names = tool_names(&requests[0]);
    for n in 0..10 {
        let name = format!("linear_tool_{n}");
        assert!(names.contains(&name.as_str()), "{names:?}");
    }
}

#[tokio::test]
async fn a_tool_set_to_never_is_not_in_the_request() {
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns("le contenu")),
        ("jarvis.files", "files.delete", returns("supprimé")),
    ]);
    let model = fakes::model(vec![says(&["Bonjour."])]);
    let gate = Arc::new(FakeGate {
        never: vec!["files.delete".to_owned()],
        ..FakeGate::default()
    });
    let events = run(&agent(&model, &tools, &gate), context("bonjour", vec![])).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    let names = tool_names(&requests[0]);
    assert!(names.contains(&"files.read"), "{names:?}");
    assert!(!names.contains(&"files.delete"), "{names:?}");
}

#[tokio::test]
async fn a_request_that_cannot_fit_the_context_is_never_sent() {
    // The current request alone takes about 40,000 tokens: nothing the loop
    // may cut makes it fit 32,768.
    let tools = FakeTools::new(&[]);
    let model = fakes::model(vec![says(&["Jamais lu."])]);
    let gate = FakeGate::allowing();
    let request = "a".repeat(120_000);
    let events = run(&agent(&model, &tools, &gate), context(&request, vec![])).await;

    let (ended, error) = status(&events);
    assert_eq!(ended, TurnStatus::Failed);
    let error = error.expect("a failed turn says why");
    assert!(error.contains("context"), "{error}");
    assert_eq!(model.requests().len(), 0, "the request went to the model");
}
