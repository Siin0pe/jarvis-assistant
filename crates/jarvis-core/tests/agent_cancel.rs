//! Interrupting a turn and the tool timeout (spec §6.2): `Done { Interrupted }`
//! within 200 ms, nothing after it, and a tool that never answers stops
//! after 30 s.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;
use std::time::{Duration, Instant};

use fakes::{Answer, Behavior, FakeGate, FakeTools, calls, context, says, status, text};
use futures::StreamExt;
use jarvis_core::AgentLoop;
use jarvis_protocol::{Engine, EngineEvent, ToolContent, TurnStatus};
use tokio_util::sync::CancellationToken;

/// The interruption budget of spec §6.2.
const INTERRUPTION: Duration = Duration::from_millis(200);

/// Starts a turn, waits for `ready` events, cancels, and checks the stream
/// ends with `Done { Interrupted }` within 200 ms with nothing after it.
async fn interrupt_after(engine: &AgentLoop, ready: usize) {
    let cancel = CancellationToken::new();
    let mut stream = engine.run_turn(context("x", vec![]), cancel.clone());
    for _ in 0..ready {
        tokio::time::timeout(Duration::from_secs(5), stream.next())
            .await
            .expect("the turn stalled before the cancel point")
            .unwrap();
    }
    // Let the turn reach its hanging wait.
    tokio::time::sleep(Duration::from_millis(50)).await;

    let cancelled_at = Instant::now();
    cancel.cancel();
    let done = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("no Done after the cancel")
        .unwrap();
    let took = cancelled_at.elapsed();
    assert!(
        matches!(
            done,
            EngineEvent::Done {
                status: TurnStatus::Interrupted,
                ..
            }
        ),
        "{done:?}"
    );
    assert!(took < INTERRUPTION, "interrupted in {took:?}");
    assert_eq!(stream.next().await, None, "an event came after Done");
}

#[tokio::test]
async fn interrupts_a_model_answer() {
    let model = fakes::model(vec![Answer::Hang(text(&["Bonjour, je"]))]);
    let engine = AgentLoop::new(model, FakeTools::new(&[]), FakeGate::allowing());
    interrupt_after(&engine, 1).await;
}

#[tokio::test]
async fn interrupts_a_running_tool_and_cancels_it() {
    let model = fakes::model(vec![calls(&[("pdf.read", "{}")])]);
    let tools = FakeTools::new(&[("jarvis.study", "pdf.read", Behavior::Hangs)]);
    let engine = AgentLoop::new(model, tools.clone(), FakeGate::allowing());
    // ToolUse, then the tool hangs.
    interrupt_after(&engine, 1).await;
    assert!(tools.cancelled.lock().unwrap()[0].is_cancelled());
}

#[tokio::test]
async fn interrupts_a_pending_permission_card() {
    let model = fakes::model(vec![calls(&[("files.delete", "{}")])]);
    let tools = FakeTools::new(&[("jarvis.files", "files.delete", fakes::returns("x"))]);
    let gate = Arc::new(FakeGate {
        hang: true,
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model, tools.clone(), gate);
    interrupt_after(&engine, 0).await;
    assert_eq!(tools.called(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn a_tool_that_never_answers_stops_after_30_s() {
    let model = fakes::model(vec![
        calls(&[("pdf.read", "{}")]),
        says(&["Le PDF ne répond pas."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.study", "pdf.read", Behavior::Hangs)]);
    let engine = AgentLoop::new(model.clone(), tools, FakeGate::allowing());

    let started = tokio::time::Instant::now();
    let events: Vec<EngineEvent> = engine
        .run_turn(context("x", vec![]), CancellationToken::new())
        .collect()
        .await;

    assert_eq!(started.elapsed(), Duration::from_secs(30));
    let timed_out = events
        .iter()
        .find_map(|event| match event {
            EngineEvent::ToolResult(result) => Some(result.clone()),
            _ => None,
        })
        .unwrap();
    assert!(timed_out.is_error);
    assert!(
        matches!(&timed_out.content[0], ToolContent::Text { text } if text.contains("within 30 s"))
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_dropped_stream_stops_the_turn() {
    // Nobody reads the turn any more: the loop stops as on a cancel, and
    // the tool it was about to run is never called.
    let model = fakes::model(vec![calls(&[("files.search", "{}")]), says(&["ok"])]);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", Behavior::Hangs)]);
    let engine = AgentLoop::new(model.clone(), tools.clone(), FakeGate::allowing());
    drop(engine.run_turn(context("x", vec![]), CancellationToken::new()));

    tokio::time::timeout(Duration::from_secs(5), async {
        while model.requests().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the turn never asked the model");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(tools.called(), Vec::<String>::new());
    assert_eq!(model.requests().len(), 1);
}
