//! A request always fits the model's context, whatever the tools: a
//! connection with many tools is named in `tools.load`'s index and loaded on
//! demand (ADR-0236), a plugin too large is left out, a tool set to
//! « Jamais » is never offered, and a request that cannot fit is never sent
//! and is told to the user.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{
    Answer, FakeGate, FakeTools, agent, calls, context, returns, run, says, status, text_of,
    tool_names, turn,
};
use jarvis_core::RegisteredTool;
use jarvis_protocol::{
    ChatError, ChatMessage, ChatRequest, EngineEvent, FinishReason, PluginId, RequestedToolCall,
    ToolContent, ToolSpec, TurnStatus, UserInput,
};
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
            ChatMessage::System(text)
            | ChatMessage::Context(text)
            | ChatMessage::Tool { text, .. } => estimated(text),
            ChatMessage::User(parts) => parts
                .iter()
                .map(|part| match part {
                    ToolContent::Text { text } => estimated(text),
                    ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => 1_280,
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
/// a schema of several arguments, about 500 tokens, owned by `owner`.
fn connection_tool(owner: &str, n: usize) -> RegisteredTool {
    RegisteredTool {
        plugin_id: PluginId::new(owner),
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

/// `files.read`, then `count` tools of `owner`.
fn with_tools_of(owner: &str, count: usize) -> Arc<FakeTools> {
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns("le contenu"))]);
    {
        let mut listed = tools.tools.lock();
        for n in 0..count {
            listed.push((connection_tool(owner, n), returns("le ticket")));
        }
    }
    tools
}

/// `files.read`, then a connection of `count` tools.
fn with_connection(count: usize) -> Arc<FakeTools> {
    with_tools_of("mcp:linear", count)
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
        assert!(names.contains(&"tools.load"), "{names:?}");
        assert!(!names.contains(&"linear_tool_0"), "{names:?}");
    }
    let index = &requests[0]
        .tools
        .iter()
        .find(|tool| tool.name == "tools.load")
        .expect("the index is offered")
        .description;
    assert!(index.contains("linear_tool_99"), "{index}");
}

#[tokio::test]
async fn a_long_history_beside_a_hundred_tools_drops_its_oldest_exchanges() {
    // Four exchanges of about 8,000 tokens each: past the context alone.
    let history: Vec<_> = (0..4)
        .map(|n| {
            turn(
                &format!("t{n}"),
                UserInput::Text {
                    attachments: None,
                    text: format!("tour-{n} {}", "a".repeat(12_000)),
                },
                &format!("réponse-{n} {}", "b".repeat(12_000)),
            )
        })
        .collect();
    let tools = with_connection(100);
    let model = fakes::model(vec![
        calls(&[("files.read", r#"{"path":"notes.txt"}"#)]),
        says(&["C'est lu."]),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("lis mes notes", history),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        let sent = sent_tokens(request);
        assert!(sent <= CONTEXT_TOKENS, "{sent} tokens");
        let texts: Vec<String> = request.messages.iter().map(text_of).collect();
        assert!(
            !texts.iter().any(|text| text.starts_with("tour-0 ")),
            "the oldest exchange is sent"
        );
        assert!(
            texts.iter().any(|text| text.starts_with("tour-3 ")),
            "the newest exchange is cut"
        );
    }
}

#[tokio::test]
async fn a_tool_loaded_on_demand_is_sent_then_called() {
    let tools = with_connection(100);
    let model = fakes::model(vec![
        calls(&[("tools.load", r#"{"tools":["linear_tool_42"]}"#)]),
        calls(&[("linear_tool_42", r#"{"id":"JAR-1"}"#)]),
        says(&["Le ticket est ouvert."]),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("ouvre le ticket JAR-1", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["linear_tool_42"]);
    let requests = model.requests();
    assert_eq!(requests.len(), 3);
    assert!(!tool_names(&requests[0]).contains(&"linear_tool_42"));
    for request in &requests[1..] {
        let names = tool_names(request);
        assert!(names.contains(&"linear_tool_42"), "{names:?}");
        assert!(!names.contains(&"linear_tool_41"), "{names:?}");
    }
    for request in &requests {
        let sent = sent_tokens(request);
        assert!(sent <= CONTEXT_TOKENS, "{sent} tokens");
    }
}

#[tokio::test]
async fn a_deferred_tool_called_without_loading_is_loaded_then_called_again() {
    let tools = with_connection(100);
    let model = fakes::model(vec![
        calls(&[("linear_tool_7", r#"{"id":"JAR-1"}"#)]),
        calls(&[("linear_tool_7", r#"{"id":"JAR-1"}"#)]),
        says(&["C'est fait."]),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("ouvre JAR-1", vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    // Run once: the first call only loaded it.
    assert_eq!(tools.called(), ["linear_tool_7"]);
    assert_eq!(gate.plans(), [["linear_tool_7"]]);
    let requests = model.requests();
    assert!(tool_names(&requests[1]).contains(&"linear_tool_7"));
}

#[tokio::test]
async fn words_before_a_call_held_until_its_tool_loads_end_their_line() {
    let tools = with_connection(100);
    let mut writes_then_calls = fakes::text(&["Je regarde."]);
    writes_then_calls.push(fakes::finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: "linear_tool_7".to_owned(),
            arguments: r#"{"id":"JAR-1"}"#.to_owned(),
        }],
    ));
    let model = fakes::model(vec![
        Answer::Events(writes_then_calls),
        says(&["C'est fait."]),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("ouvre JAR-1", vec![]),
    )
    .await;

    let said: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, "Je regarde.\nC'est fait.");
}

#[tokio::test]
async fn a_plugin_too_large_for_the_context_is_left_out_whole() {
    let tools = with_tools_of("jarvis.big", 100);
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
    for request in &model.requests() {
        let sent = sent_tokens(request);
        assert!(sent <= CONTEXT_TOKENS, "{sent} tokens");
        let names = tool_names(request);
        assert!(names.contains(&"files.read"), "{names:?}");
        assert!(!names.contains(&"linear_tool_0"), "{names:?}");
    }
}

#[tokio::test]
async fn a_connection_that_fits_is_sent_whole() {
    // 5 × about 500 tokens: within a tenth of the context.
    let tools = with_connection(5);
    let model = fakes::model(vec![says(&["Bonjour."])]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("bonjour", vec![])).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    let names = tool_names(&requests[0]);
    assert!(!names.contains(&"tools.load"), "{names:?}");
    for n in 0..5 {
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
    assert_eq!(
        said(&events),
        "\nC'est trop long pour moi. Raccourcis ta demande."
    );
}

#[tokio::test]
async fn a_request_the_server_finds_too_long_is_told_to_the_user() {
    let tools = FakeTools::new(&[]);
    let model = fakes::model(vec![Answer::Fail(ChatError::ContextFull(
        "request (40000 tokens) exceeds the available context size (32768 tokens)".to_owned(),
    ))]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("bonjour", vec![])).await;

    let (ended, error) = status(&events);
    assert_eq!(ended, TurnStatus::Failed);
    assert!(error.is_some_and(|error| error.contains("context")));
    assert_eq!(
        said(&events),
        "\nC'est trop long pour moi. Raccourcis ta demande."
    );
}

/// The text the turn streamed.
fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}
