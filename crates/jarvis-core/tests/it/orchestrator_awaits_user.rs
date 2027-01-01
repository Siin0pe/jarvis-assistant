//! A turn that waits for the user outside Jarvis, a sign-in in the browser
//! (ADR-0238): what is shown meanwhile, and what ends the wait or leaves it.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::orchestrator as support;
use crate::support::time;

use std::sync::Arc;

use jarvis_core::{Delivery, EventBus, Orchestrator};
use jarvis_protocol::mock::{MockSpeechJudge, MockVoiceLink};
use jarvis_protocol::{
    CORE_PLUGIN, EngineEvent, Event, EventEnvelope, Lang, Notice, NoticeLevel, PluginId,
    SpokenIntent, ToolCall, ToolCallId, ToolOutcome, ToolResult, TurnStatus,
};
use serde_json::json;
use support::{DrivenEngine, said, setup_engine_judged, until, wake};
use time::after;
use tokio::sync::broadcast::Receiver;
use tokio::task::JoinHandle;

const AWAITED: &str = "J'attends que tu te connectes à Gmail dans ton navigateur.";

struct Waiting {
    _orchestrator: Arc<Orchestrator>,
    engine: Arc<DrivenEngine>,
    voice: Arc<MockVoiceLink>,
    judge: Arc<MockSpeechJudge>,
    bus: EventBus,
    events: Receiver<EventEnvelope>,
    /// What says the wait.
    notice: Notice,
    _listener: JoinHandle<()>,
}

/// The next notice.
async fn next_notice(events: &mut Receiver<EventEnvelope>) -> EventEnvelope {
    until(events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await
    .pop()
    .unwrap()
}

/// A request said aloud whose call waits for the user, the answers spoken.
async fn waiting() -> Waiting {
    let engine = Arc::new(DrivenEngine::default());
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let judge = Arc::new(MockSpeechJudge::new(Vec::new()));
    let orchestrator = setup_engine_judged(
        engine.clone(),
        voice.clone(),
        bus.clone(),
        true,
        judge.clone(),
    );
    let listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    voice.emit(said("Lis mes mails.", Lang::Fr));
    until(&mut events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    engine.send(EngineEvent::ToolUse(ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: "connections.link".into(),
        arguments: json!({ "account": "gmail" }),
        decision: None,
        summary: None,
        label: None,
    }));
    engine.send(EngineEvent::ToolAwaitsUser(AWAITED.into()));
    let shown = next_notice(&mut events).await;
    assert!(shown.turn_id.is_some(), "the notice is the turn's (ENF-10)");
    let Event::Notice { notice } = shown.event else {
        unreachable!("a notice");
    };
    Waiting {
        _orchestrator: orchestrator,
        engine,
        voice,
        judge,
        bus,
        events,
        notice,
        _listener: listener,
    }
}

/// Waits until what says the wait is closed.
async fn closed(w: &mut Waiting) {
    let id = w.notice.id.clone();
    until(
        &mut w.events,
        |envelope| matches!(&envelope.event, Event::NoticeClosed { id: closed } if *closed == id),
    )
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_wait_is_shown_never_said_and_closed_by_the_calls_result() {
    let mut w = waiting().await;
    assert_eq!(w.notice.text, AWAITED);
    assert!(!w.notice.spoken, "« stop » in it would end the turn");
    after(60_000).await;
    assert_eq!(w.voice.spoken(), []);

    w.engine.send(EngineEvent::ToolResult {
        result: ToolResult {
            call_id: ToolCallId::new("c1"),
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            receipt: None,
            awaits: None,
            recorded: None,
            names: None,
        },
        duration: None,
    });
    closed(&mut w).await;
}

#[tokio::test(start_paused = true)]
async fn a_reminder_and_a_sentence_for_someone_else_leave_the_wait_and_stop_ends_it() {
    let mut w = waiting().await;
    // Past the 8 s in which Jarvis hears a request without his name.
    after(8_001).await;
    w.bus.notify(
        NoticeLevel::Info,
        "Rappel : le four".into(),
        Delivery::Shown,
    );
    let rung = next_notice(&mut w.events).await;
    assert_eq!(rung.turn_id, None);
    w.judge.queue(Some(SpokenIntent::Nothing));
    w.voice.emit(said("On mange dans dix minutes", Lang::Fr));
    after(1_000).await;
    while let Ok(envelope) = w.events.try_recv() {
        assert!(
            !matches!(
                envelope.event,
                Event::TurnEnded { .. } | Event::TurnStarted { .. } | Event::NoticeClosed { .. }
            ),
            "the turn still waits: {envelope:?}"
        );
    }

    w.voice.emit(said("Stop.", Lang::Fr));
    closed(&mut w).await;
    until(&mut w.events, |envelope| {
        matches!(
            envelope.event,
            Event::TurnEnded {
                status: TurnStatus::Interrupted,
                ..
            }
        )
    })
    .await;
}
