//! A turn started by `tool.run`: the one call of a plugin's window or
//! button, reviewed by the gate, without the model.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, context, returns, run, status};
use jarvis_protocol::{EngineEvent, PluginId, RequestedAction, ToolContent, TurnStatus, UserInput};
use serde_json::json;

/// A turn of the reminders' window running `tool` of `plugin`.
fn action(plugin: &str, tool: &str) -> jarvis_protocol::TurnContext {
    let mut turn = context("", vec![]);
    turn.turn.input = UserInput::Action {
        plugin_id: PluginId::new(plugin),
        text: "Lister les rappels".to_owned(),
    };
    turn.action = Some(RequestedAction {
        plugin_id: PluginId::new(plugin),
        tool: tool.to_owned(),
        arguments: json!({}),
    });
    turn
}

#[tokio::test]
async fn a_run_tool_is_reviewed_and_run_without_the_model() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[(
        "jarvis.reminders",
        "reminders.list",
        returns("- r1: « Appeler Paul »"),
    )]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        action("jarvis.reminders", "reminders.list"),
    )
    .await;

    assert_eq!(status(&events), (TurnStatus::Done, None));
    assert_eq!(tools.called(), ["reminders.list"]);
    assert_eq!(gate.plans(), [vec!["reminders.list".to_owned()]]);
    assert!(model.requests().is_empty(), "the model was asked");
    let result = events
        .iter()
        .find_map(|event| match event {
            EngineEvent::ToolResult { result, .. } => Some(result),
            _ => None,
        })
        .expect("a result");
    assert_eq!(
        result.content,
        [ToolContent::Text {
            text: "- r1: « Appeler Paul »".to_owned()
        }]
    );
}

#[tokio::test]
async fn a_window_cannot_run_another_plugins_tool() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("")),
        ("jarvis.files", "files.delete", returns("deleted")),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        action("jarvis.reminders", "files.delete"),
    )
    .await;

    let (status, error) = status(&events);
    assert_eq!(status, TurnStatus::Failed);
    assert!(
        error.is_some_and(|error| error.contains("files.delete")),
        "{events:?}"
    );
    assert!(tools.called().is_empty(), "{:?}", tools.called());
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
}

#[tokio::test]
async fn a_tool_of_a_plugin_that_does_not_run_is_refused() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        action("jarvis.reminders", "reminders.list"),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Failed);
    assert_eq!(tools.called(), Vec::<String>::new());
}

#[tokio::test]
async fn a_refused_run_tool_does_not_run() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.done", returns("done"))]);
    let gate = std::sync::Arc::new(FakeGate {
        refuse: vec!["reminders.done".to_owned()],
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        action("jarvis.reminders", "reminders.done"),
    )
    .await;

    assert_eq!(tools.called(), Vec::<String>::new());
    assert!(
        events
            .iter()
            .any(|event| matches!(event, EngineEvent::ToolRefused(_))),
        "{events:?}"
    );
}
