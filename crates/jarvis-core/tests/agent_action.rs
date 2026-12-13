//! `tool.run`: the one call of a plugin's window or button, run without
//! the model, unseen when the gate lets a read run so, else in a turn.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use fakes::{FakeGate, FakeTools, agent, context, returns, run, status};
use jarvis_protocol::{
    Engine, EngineEvent, Lang, PluginId, RequestedAction, ToolContent, ToolOutcome, TurnStatus,
    UserInput,
};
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

/// What the reminders' window asks: `tool` of `plugin`, no argument.
fn asked(plugin: &str, tool: &str) -> RequestedAction {
    RequestedAction {
        plugin_id: PluginId::new(plugin),
        tool: tool.to_owned(),
        arguments: json!({}),
    }
}

#[tokio::test]
async fn a_read_the_gate_lets_run_unseen_runs_outside_any_turn() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[(
        "jarvis.reminders",
        "reminders.list",
        returns("- r1: « Appeler Paul »"),
    )]);
    let gate = std::sync::Arc::new(FakeGate {
        unseen: vec!["reminders.list".to_owned()],
        ..FakeGate::default()
    });
    let result = agent(&model, &tools, &gate)
        .run_unseen(&asked("jarvis.reminders", "reminders.list"), Lang::Fr)
        .await
        .expect("run unseen");

    assert_eq!(result.outcome, ToolOutcome::Done);
    assert_eq!(
        result.content,
        [ToolContent::Text {
            text: "- r1: « Appeler Paul »".to_owned()
        }]
    );
    assert_eq!(tools.called(), ["reminders.list"]);
    assert_eq!(gate.plans(), Vec::<Vec<String>>::new());
    assert!(model.requests().is_empty(), "the model was asked");
}

#[tokio::test]
async fn a_call_the_gate_would_show_does_not_run_unseen() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.done", returns("done"))]);
    let gate = FakeGate::allowing();
    let result = agent(&model, &tools, &gate)
        .run_unseen(&asked("jarvis.reminders", "reminders.done"), Lang::Fr)
        .await;

    assert_eq!(result, None);
    assert_eq!(tools.called(), Vec::<String>::new());
}

#[tokio::test]
async fn another_plugins_tool_never_runs_unseen() {
    let model = fakes::model(vec![]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("")),
        ("jarvis.files", "files.list", returns("secret.txt")),
    ]);
    let gate = std::sync::Arc::new(FakeGate {
        unseen: vec!["files.list".to_owned()],
        ..FakeGate::default()
    });
    let loop_ = agent(&model, &tools, &gate);

    assert_eq!(
        loop_
            .run_unseen(&asked("jarvis.reminders", "files.list"), Lang::Fr)
            .await,
        None
    );
    assert_eq!(
        loop_
            .run_unseen(&asked("jarvis.mail", "files.list"), Lang::Fr)
            .await,
        None
    );
    assert_eq!(tools.called(), Vec::<String>::new());
}
