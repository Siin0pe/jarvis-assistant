//! The context the agent loop sends stays within the model profile's budget:
//! the oldest history turns are dropped, and a tool result too
//! long to fit is truncated, telling the model so.

use crate::support::fakes;

use fakes::{
    Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says, status, text_of, turn,
};
use jarvis_protocol::{ChatMessage, ChatRequest, ToolContent, TurnStatus, UserInput};

/// The budget of the standard profile (32,768 tokens, §6.3): 24,000 tokens.
const BUDGET_TOKENS: usize = 24_000;

/// One token per 3 bytes of UTF-8, the estimate the core uses.
fn estimated(text: &str) -> usize {
    text.len().div_ceil(3)
}

/// What the core counts for one message: its text, images and tool calls.
fn message_tokens(message: &ChatMessage) -> usize {
    match message {
        ChatMessage::System(text) | ChatMessage::Context(text) | ChatMessage::Tool { text, .. } => {
            estimated(text)
        }
        ChatMessage::User(parts) => parts
            .iter()
            .map(|part| match part {
                ToolContent::Text { text } => estimated(text),
                ToolContent::Image { .. } => 1_280,
                ToolContent::ResourceLink { uri, name, .. } => estimated(uri) + estimated(name),
            })
            .sum(),
        ChatMessage::Assistant { text, tool_calls } => {
            estimated(text)
                + tool_calls
                    .iter()
                    .map(|call| estimated(&call.name) + estimated(&call.arguments))
                    .sum::<usize>()
        }
    }
}

/// The estimated tokens of a request.
fn tokens(request: &ChatRequest) -> usize {
    request.messages.iter().map(message_tokens).sum()
}

#[tokio::test]
async fn a_long_history_then_a_huge_tool_result_stay_within_the_budget() {
    // Four turns of about 8,000 tokens each: twice the standard budget.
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

    // A tool result far larger than the whole budget.
    let huge = format!("début {}", "x".repeat(240_000));
    let model = fakes::model(vec![
        calls(&[("files.read", r#"{"path":"gros.txt"}"#)]),
        says(&["J'ai lu le début."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns(&huge))]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("la demande en cours", history),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    assert_eq!(requests.len(), 2);

    // Before the tool: the newest turns are kept, the oldest dropped, and the
    // system prompt and the current request go whatever the history's size.
    let first = &requests[0];
    assert!(tokens(first) <= BUDGET_TOKENS, "{} tokens", tokens(first));
    assert!(matches!(
        first.messages.first(),
        Some(ChatMessage::System(_))
    ));
    let [_, history @ .., ChatMessage::Context(_), last] = first.messages.as_slice() else {
        panic!("no request with its context: {:?}", first.messages);
    };
    assert_eq!(text_of(last), "la demande en cours");
    let history_texts: Vec<String> = history.iter().map(text_of).collect();
    let kept = |prefix: &str| history_texts.iter().any(|text| text.starts_with(prefix));
    assert!(kept("tour-2 "), "{history_texts:?}");
    assert!(kept("tour-3 "), "{history_texts:?}");
    assert!(!kept("tour-0 "), "{history_texts:?}");
    assert!(!kept("tour-1 "), "{history_texts:?}");

    // After the tool: still within the budget, the current request present,
    // and the huge result cut with a note instead of dropped.
    let second = &requests[1];
    assert!(tokens(second) <= BUDGET_TOKENS, "{} tokens", tokens(second));
    assert!(matches!(
        second.messages.first(),
        Some(ChatMessage::System(_))
    ));
    assert!(
        second
            .messages
            .iter()
            .any(|message| text_of(message) == "la demande en cours")
    );
    let Some(result) = second.messages.iter().find_map(|message| match message {
        ChatMessage::Tool { text, .. } => Some(text),
        _ => None,
    }) else {
        panic!("no tool result in the second request");
    };
    assert!(result.len() < huge.len(), "{} bytes kept", result.len());
    // The result takes half the budget at most: the latest turn stays.
    assert!(estimated(result) <= BUDGET_TOKENS / 2);
    assert!(
        second
            .messages
            .iter()
            .any(|message| text_of(message).starts_with("tour-3 "))
    );
    assert!(
        result.contains("truncated"),
        "{}",
        &result[result.len() - 120..]
    );
}

#[tokio::test]
async fn the_request_after_the_last_step_is_bounded_too() {
    // Twelve steps, each reading a result larger than the budget, then the
    // wrap-up request with the tools removed (§6.2).
    let mut answers: Vec<_> = (0..12)
        .map(|n| calls(&[("files.read", &format!(r#"{{"path":"gros{n}.txt"}}"#))]))
        .collect();
    answers.push(says(&["Voilà ce que j'ai fait."]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns(&"x".repeat(240_000)))]);
    let gate = FakeGate::allowing();
    run(&agent(&model, &tools, &gate), context("lis tout", vec![])).await;

    let requests = model.requests();
    assert_eq!(requests.len(), 13);
    for request in &requests {
        assert!(
            tokens(request) <= BUDGET_TOKENS,
            "{} tokens",
            tokens(request)
        );
    }
}

/// What the core counts for the tools' definitions sent with a request.
fn tool_tokens(request: &ChatRequest) -> usize {
    request
        .tools
        .iter()
        .map(|tool| {
            estimated(&tool.name)
                + estimated(&tool.description)
                + estimated(&tool.input_schema.to_string())
        })
        .sum()
}

#[tokio::test]
async fn a_small_profile_bounds_every_request_tools_included() {
    let history = vec![turn(
        "t0",
        UserInput::Text {
            attachments: None,
            text: "a".repeat(9_000),
        },
        &"b".repeat(9_000),
    )];
    let read = || calls(&[("files.read", r#"{"path":"gros.txt"}"#)]);
    let model = fakes::model(vec![read(), read(), read(), says(&["Lu."])]);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns(&"x".repeat(60_000)))]);
    let gate = FakeGate::allowing();
    let mut context = context("lis", history);
    context.profile.ctx_size = 8_192;
    let events = run(&agent(&model, &tools, &gate), context).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    assert_eq!(requests.len(), 4);
    for request in &requests {
        assert!(tool_tokens(request) > 0);
        let sent = tokens(request) + tool_tokens(request);
        // 8,192 × 24,000 / 32,768.
        assert!(sent <= 6_000, "{sent} tokens");
    }
}

#[tokio::test]
async fn images_count_so_the_history_and_then_the_older_ones_go() {
    // About 15,000 tokens of history: with 1,280 per capture, the budget of
    // 24,000 holds it beside one capture, not beside nine.
    let history = vec![turn(
        "t0",
        UserInput::Text {
            attachments: None,
            text: format!("ancien {}", "a".repeat(22_500)),
        },
        &"b".repeat(22_500),
    )];
    let capture = Behavior::Returns(vec![ToolContent::Image {
        mime_type: "image/png".to_owned(),
        data: "iVBORw0KGgo=".to_owned(),
    }]);
    // A different call each step: the same one would end the turn sooner.
    let mut answers: Vec<_> = (0..11)
        .map(|n| calls(&[("screen.look", &format!(r#"{{"screen":{n}}}"#))]))
        .collect();
    answers.push(says(&["Vu."]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.screen", "screen.look", capture)]);
    let gate = FakeGate::allowing();
    let events = run(&agent(&model, &tools, &gate), context("regarde", history)).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let requests = model.requests();
    assert_eq!(requests.len(), 12);
    let images = |request: &ChatRequest| {
        request
            .messages
            .iter()
            .filter_map(|message| match message {
                ChatMessage::User(parts) => Some(parts),
                _ => None,
            })
            .flatten()
            .filter(|part| matches!(part, ToolContent::Image { .. }))
            .count()
    };
    let has_history = |request: &ChatRequest| {
        request
            .messages
            .iter()
            .any(|message| text_of(message).starts_with("ancien "))
    };
    // Half the budget holds nine captures: the newest stay.
    assert_eq!(images(&requests[9]), 9);
    assert_eq!(images(&requests[11]), 9);
    // Counted at nothing, the captures would never push the history out.
    assert!(has_history(&requests[1]));
    assert!(!has_history(&requests[11]));
    assert!(
        requests
            .iter()
            .all(|request| tokens(request) <= BUDGET_TOKENS)
    );
    assert!(
        requests[11]
            .messages
            .iter()
            .any(|message| text_of(message).contains("older image was removed"))
    );
}
