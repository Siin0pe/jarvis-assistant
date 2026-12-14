//! A slow tool's sentence (ADR-0108): streamed by the loop as the call
//! starts, in the turn's language, and never given to the model.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{EngineEvent, Lang, TurnStatus};

#[tokio::test]
async fn a_slow_tool_says_its_wait_between_its_start_and_its_run() {
    let model = fakes::model(vec![
        calls(&[
            ("screen.list", "{}"),
            ("screen.look", "{}"),
            ("screen.look", r#"{"screen":"all"}"#),
        ]),
        says(&["Je vois un mail."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.screen", "screen.list", returns("1 screen")),
        ("jarvis.screen", "screen.look", returns("an image")),
    ]);
    let gate = Arc::new(FakeGate {
        slow: vec!["screen.look".to_owned()],
        ..FakeGate::default()
    });
    let mut turn = context("regarde mon écran", vec![]);
    turn.turn.lang = Lang::En;
    let events = run(&agent(&model, &tools, &gate), turn).await;

    let kinds: Vec<String> = events
        .iter()
        .map(|event| match event {
            EngineEvent::ToolUse(call) => format!("use {}", call.tool),
            EngineEvent::ToolSlow(text) => format!("slow {text}"),
            EngineEvent::ToolResult { .. } => "result".to_owned(),
            EngineEvent::TextDelta(_) => "text".to_owned(),
            EngineEvent::Done { .. } => "done".to_owned(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "use screen.list",
            "result",
            "use screen.look",
            "slow En: screen.look",
            "result",
            "use screen.look",
            "slow En: screen.look",
            "result",
            "text",
            "done"
        ]
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
    // The sentence is the core's: the model never reads it.
    let second = &model.requests()[1];
    let sent = format!("{:?}", second.messages);
    assert!(!sent.contains("En: screen.look"), "{sent}");
}

#[tokio::test]
async fn a_refused_slow_tool_says_nothing() {
    let model = fakes::model(vec![calls(&[("screen.look", "{}")]), says(&["Non."])]);
    let tools = FakeTools::new(&[("jarvis.screen", "screen.look", returns("an image"))]);
    let gate = Arc::new(FakeGate {
        slow: vec!["screen.look".to_owned()],
        refuse: vec!["screen.look".to_owned()],
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("regarde mon écran", vec![]),
    )
    .await;
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, EngineEvent::ToolSlow(_))),
        "{events:?}"
    );
    assert_eq!(tools.called(), [] as [&str; 0]);
}
