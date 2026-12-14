//! `tool.run` at the orchestrator: a read the gate lets run unseen is
//! answered with its result and starts no turn; any other call starts one.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, returns};
use jarvis_core::AgentLoop;
use jarvis_protocol::{
    Command, CommandOutcome, Event, PluginId, ToolContent, ToolOutcome, TurnStatus,
};
use serde_json::json;
use support::{setup_engine, until_ended};

/// The reminders' window asking `tool`.
fn run(tool: &str) -> Command {
    Command::ToolRun {
        plugin_id: PluginId::new("jarvis.reminders"),
        tool: tool.to_owned(),
        arguments: json!({}),
        label: "Lister les rappels".to_owned(),
    }
}

/// An orchestrator whose gate lets `unseen` run unseen.
fn orchestrator(
    unseen: &[&str],
) -> (
    Arc<jarvis_core::Orchestrator>,
    tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    Arc<FakeTools>,
) {
    let tools = FakeTools::new(&[
        (
            "jarvis.reminders",
            "reminders.list",
            returns("- r1: « Pain »"),
        ),
        (
            "jarvis.reminders",
            "reminders.done",
            returns("Reminder done."),
        ),
    ]);
    let gate = Arc::new(FakeGate {
        unseen: unseen.iter().map(|tool| (*tool).to_owned()).collect(),
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(fakes::model(vec![]), tools.clone(), gate);
    let (orchestrator, events) = setup_engine(Arc::new(engine));
    (orchestrator, events, tools)
}

#[tokio::test]
async fn a_read_run_unseen_is_the_answer_and_starts_no_turn() {
    let (orchestrator, mut events, tools) = orchestrator(&["reminders.list"]);
    let outcome = orchestrator
        .try_handle(run("reminders.list"))
        .await
        .unwrap();

    let CommandOutcome::ToolAnswered { result } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(result.outcome, ToolOutcome::Done);
    assert_eq!(
        result.content,
        [ToolContent::Text {
            text: "- r1: « Pain »".to_owned()
        }]
    );
    assert_eq!(tools.called(), ["reminders.list"]);
    while let Ok(envelope) = events.try_recv() {
        assert!(
            !matches!(
                envelope.event,
                Event::TurnStarted { .. } | Event::ToolCall { .. }
            ),
            "{envelope:?}"
        );
    }
}

#[tokio::test]
async fn a_change_starts_a_turn_that_runs_it() {
    let (orchestrator, mut events, tools) = orchestrator(&["reminders.list"]);
    let outcome = orchestrator
        .try_handle(run("reminders.done"))
        .await
        .unwrap();

    let CommandOutcome::TurnStarted { turn_id } = outcome else {
        panic!("{outcome:?}");
    };
    let ended = until_ended(&mut events, &turn_id).await;
    assert!(
        ended.iter().any(|envelope| matches!(
            envelope.event,
            Event::TurnEnded {
                status: TurnStatus::Done,
                ..
            }
        )),
        "{ended:?}"
    );
    assert_eq!(tools.called(), ["reminders.done"]);
}
