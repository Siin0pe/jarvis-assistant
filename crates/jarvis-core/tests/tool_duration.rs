//! How long a tool ran, measured by the loop around the call and carried by
//! its result for the HUD's chronometer.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;
use std::time::Duration;

use fakes::{Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says};
use jarvis_protocol::{EngineEvent, ToolContent, ToolOutcome};

/// Each result's outcome with the duration it carries.
fn durations(events: &[EngineEvent]) -> Vec<(ToolOutcome, Option<Duration>)> {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, duration } => Some((result.outcome, *duration)),
            _ => None,
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_result_carries_how_long_its_tool_ran() {
    let model = fakes::model(vec![calls(&[("files.search", "{}")]), says(&["Trouvé."])]);
    let ran = Behavior::Takes(
        Duration::from_millis(1_200),
        vec![ToolContent::Text {
            text: "a.txt".into(),
        }],
    );
    let tools = FakeTools::new(&[("jarvis.files", "files.search", ran)]);
    let gate = FakeGate::allowing();

    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;

    assert_eq!(
        durations(&events),
        [(ToolOutcome::Done, Some(Duration::from_millis(1_200)))]
    );
}

#[tokio::test(start_paused = true)]
async fn a_refused_call_carries_no_duration() {
    let model = fakes::model(vec![
        calls(&[("files.search", "{}"), ("files.delete", "{}")]),
        says(&["ok"]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.search", returns("ok")),
        ("jarvis.files", "files.delete", returns("deleted")),
    ]);
    let gate = Arc::new(FakeGate {
        refuse: vec!["files.delete".into()],
        ..FakeGate::default()
    });

    let events = run(&agent(&model, &tools, &gate), context("x", vec![])).await;

    assert_eq!(
        durations(&events),
        [
            (ToolOutcome::Done, Some(Duration::ZERO)),
            (ToolOutcome::Refused, None)
        ]
    );
}
