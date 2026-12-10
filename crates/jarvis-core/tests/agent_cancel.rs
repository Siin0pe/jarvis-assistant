//! Interrupting a turn and the tool timeout (spec §6.2): `Done { Interrupted }`
//! within 200 ms, nothing after it, and a tool that never answers stops
//! after 30 s.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;

use fakes::{Answer, Behavior, FakeGate, FakeTools, calls, context, says, status, text};
use futures::StreamExt;
use jarvis_core::{AgentLoop, ENGINE_EVENTS_KEPT};
use jarvis_protocol::ToolOutcome;
use jarvis_protocol::{
    AnswerStream, ChatError, ChatEvent, ChatModel, ChatRequest, Engine, EngineEvent, ToolContent,
    TurnStatus,
};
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
    assert!(tools.cancelled.lock()[0].is_cancelled());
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
    assert_eq!(timed_out.outcome, ToolOutcome::Failed);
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

/// A model that answers text without end, counts what the loop pulled,
/// and tells when its answer is dropped (the request stops).
#[derive(Default)]
struct Endless {
    pulled: Arc<AtomicUsize>,
    dropped: Arc<AtomicBool>,
}

struct EndlessStream {
    pulled: Arc<AtomicUsize>,
    dropped: Arc<AtomicBool>,
}

impl Drop for EndlessStream {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

#[async_trait]
impl ChatModel for Endless {
    async fn chat(&self, _: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        Ok(Box::new(EndlessStream {
            pulled: Arc::clone(&self.pulled),
            dropped: Arc::clone(&self.dropped),
        }))
    }
}

#[async_trait]
impl AnswerStream for EndlessStream {
    async fn next(&mut self) -> Result<Option<ChatEvent>, ChatError> {
        self.pulled.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        Ok(Some(ChatEvent::Text("mot ".to_owned())))
    }
}

#[tokio::test]
async fn a_turn_nobody_reads_waits_instead_of_piling_up_and_still_stops() {
    // The orchestrator stops reading (busy, or frozen): the loop pulls no
    // more than the channel holds, then waits; a cancel still ends it.
    let model = Arc::new(Endless::default());
    let pulled = Arc::clone(&model.pulled);
    let dropped = Arc::clone(&model.dropped);
    let engine = AgentLoop::new(model, FakeTools::new(&[]), FakeGate::allowing());
    let cancel = CancellationToken::new();
    let mut stream = engine.run_turn(context("x", vec![]), cancel.clone());
    // Waits for the channel to fill, not for a fixed time: a loaded runner
    // had not filled it after 200 ms (JAR-210).
    tokio::time::timeout(Duration::from_secs(5), async {
        while pulled.load(Ordering::SeqCst) <= ENGINE_EVENTS_KEPT {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the loop never filled the channel");
    let waiting = pulled.load(Ordering::SeqCst);
    assert!(
        waiting <= ENGINE_EVENTS_KEPT + 2,
        "the loop pulled {waiting} deltas for a channel of {ENGINE_EVENTS_KEPT}"
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(pulled.load(Ordering::SeqCst), waiting, "it kept pulling");

    // Still nobody reads: the cancel alone stops the model's request,
    // within the interruption budget.
    cancel.cancel();
    let cancelled_at = Instant::now();
    while !dropped.load(Ordering::SeqCst) && cancelled_at.elapsed() < INTERRUPTION {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(
        dropped.load(Ordering::SeqCst),
        "the request still ran {INTERRUPTION:?} after the cancel"
    );
    let done = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match stream.next().await {
                Some(EngineEvent::TextDelta(_)) => {}
                other => return other,
            }
        }
    })
    .await
    .expect("no Done after the cancel");
    assert!(
        matches!(
            done,
            Some(EngineEvent::Done {
                status: TurnStatus::Interrupted,
                ..
            })
        ),
        "{done:?}"
    );
}
