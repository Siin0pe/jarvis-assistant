//! The wait announcement of a slow turn, on tokio's paused clock:
//! `turn.working` at 1.5 s without text or at a tool call, one spoken notice
//! at 6 s, nothing when the answer comes quickly, and no timer left once the
//! turn ends, is interrupted or « stop » is said.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::orchestrator as support;

use std::sync::Arc;

use parking_lot::Mutex;
use std::time::Duration;

use jarvis_core::{EVENTS_KEPT, EventBus, Orchestrator};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    AlwaysOffer, Command, EngineEvent, Event, EventEnvelope, Lang, PlanId, PlannedCall, PluginId,
    ToolCall, ToolCallId, ToolOutcome, ToolPlan, ToolResult, TurnId, TurnStatus, VoiceEvent,
};
use serde_json::json;
use support::{DrivenEngine, ask, done, setup_engine_on};
use tokio::sync::broadcast;
use tokio::time::Instant;

struct Setup {
    orchestrator: Arc<Orchestrator>,
    engine: Arc<DrivenEngine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    /// When the test started, on the paused clock.
    t0: Instant,
    seen: Arc<Mutex<Vec<(u64, Seen)>>>,
}

impl Setup {
    /// Types `text`, which starts a turn.
    async fn ask(&self, text: &str) -> TurnId {
        self.orchestrator.submit(ask(text)).await.unwrap()
    }

    /// The announcements and ends published since the last call, each with
    /// its time since `t0`. Lets every woken task run first.
    async fn seen(&self) -> Vec<(u64, Seen)> {
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        std::mem::take(&mut *self.seen.lock())
    }

    /// Waits until `millis` after `t0`: the paused clock moves to each timer
    /// due on the way.
    async fn at(&self, millis: u64) {
        tokio::time::sleep_until(self.t0 + Duration::from_millis(millis)).await;
    }
}

fn setup(voice_output: bool) -> Setup {
    let engine = Arc::new(DrivenEngine::default());
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let t0 = Instant::now();
    let seen = Arc::new(Mutex::new(Vec::new()));
    // Stamps each event when it is published: the paused clock does not move
    // while a woken task waits to run.
    tokio::spawn(collect(bus.subscribe(), t0, Arc::clone(&seen)));
    let orchestrator = setup_engine_on(engine.clone(), voice.clone(), bus.clone(), voice_output);
    Setup {
        orchestrator,
        engine,
        voice,
        bus,
        t0,
        seen,
    }
}

/// What a test looks at: the wait's announcements, when they came.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Working,
    /// A spoken notice; `of_turn` when it carries the turn's id (ENF-10).
    Notice {
        text: String,
        spoken: bool,
        of_turn: bool,
    },
    /// A notice closed.
    Closed,
    Ended(TurnStatus),
    /// The collector fell behind the bus: events were lost, so a test that
    /// did not flood the bus on purpose fails on it.
    Lagged,
}

/// Records the wait's announcements and the turns' ends, with their time.
async fn collect(
    mut events: broadcast::Receiver<EventEnvelope>,
    t0: Instant,
    seen: Arc<Mutex<Vec<(u64, Seen)>>>,
) {
    loop {
        let received = events.recv().await;
        let at = millis(t0);
        let event = match received.map(|envelope| (envelope.turn_id, envelope.event)) {
            Err(broadcast::error::RecvError::Closed) => break,
            Err(broadcast::error::RecvError::Lagged(_)) => Seen::Lagged,
            Ok((_, Event::TurnWorking)) => Seen::Working,
            Ok((turn_id, Event::Notice { notice })) => Seen::Notice {
                text: notice.text,
                spoken: notice.spoken,
                of_turn: turn_id.is_some(),
            },
            Ok((_, Event::NoticeClosed { .. })) => Seen::Closed,
            Ok((_, Event::TurnEnded { status, .. })) => Seen::Ended(status),
            Ok(_) => continue,
        };
        seen.lock().push((at, event));
    }
}

fn millis(t0: Instant) -> u64 {
    u64::try_from(t0.elapsed().as_millis()).unwrap()
}

fn tool_call() -> ToolCall {
    tool_call_with_id("c1")
}

fn tool_call_with_id(id: &str) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(id),
        plugin_id: PluginId::new("jarvis.websearch"),
        tool: "search".into(),
        arguments: json!({ "query": "météo" }),
        decision: None,
        summary: None,
        label: None,
    }
}

fn tool_result(id: &str) -> EngineEvent {
    EngineEvent::ToolResult {
        result: ToolResult {
            call_id: ToolCallId::new(id),
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            awaits: None,
            answer: None,
            receipt: None,
            names: std::collections::BTreeMap::new(),
        },
        duration: None,
    }
}

/// The spoken announcement of a French turn, as seen.
fn spoken_notice(spoken: bool) -> Seen {
    Seen::Notice {
        text: "Je m'en occupe.".into(),
        spoken,
        of_turn: true,
    }
}

/// A plan announced by the permission gate.
fn plan(id: &str, announcement: &str, needs_validation: bool) -> Event {
    Event::ToolPlan {
        plan: ToolPlan {
            id: PlanId::new(id),
            announcement: announcement.into(),
            calls: vec![PlannedCall {
                call: tool_call(),
                summary: announcement.into(),
                read_only: false,
                reason: None,
                needs_validation,
                value: None,
                folder: None,
                always: AlwaysOffer::Never,
                connection: None,
            }],
            untrusted_sources: Vec::new(),
        },
    }
}

#[tokio::test(start_paused = true)]
async fn a_slow_turn_shows_it_at_1_5_s_then_says_it_once_at_6_s() {
    let s = setup(true);
    s.ask("cherche la météo").await;

    s.at(1_499).await;
    assert_eq!(s.seen().await, []);
    s.at(6_000).await;
    assert_eq!(
        s.seen().await,
        [(1_500, Seen::Working), (6_000, spoken_notice(true))]
    );
    assert_eq!(s.voice.spoken().len(), 1);
    assert_eq!(s.voice.spoken()[0].1, "Je m'en occupe.");
    // Said once: a minute more of waiting says nothing.
    s.at(66_000).await;
    assert_eq!(s.seen().await, []);
    // The answer closes the notice.
    s.engine
        .send(EngineEvent::TextDelta("Il fera beau.".into()));
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (66_000, Seen::Closed),
            (66_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_quick_answer_announces_nothing() {
    let s = setup(true);
    s.ask("salut").await;
    s.at(1_000).await;
    s.engine.send(EngineEvent::TextDelta("Salut !".into()));
    s.at(1_200).await;
    s.engine.send(done(TurnStatus::Done));
    // The turn's timers end with it: nothing comes later.
    s.at(60_000).await;
    assert_eq!(s.seen().await, [(1_200, Seen::Ended(TurnStatus::Done))]);
}

#[tokio::test(start_paused = true)]
async fn an_answer_under_way_is_never_cut_by_the_spoken_one() {
    let s = setup(true);
    s.ask("raconte").await;
    s.at(1_000).await;
    s.engine.send(EngineEvent::TextDelta("Alors, ".into()));
    // No text for 1.5 s after the last: shown again, never said.
    s.at(20_000).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (2_500, Seen::Working),
            (20_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_tool_call_shows_it_at_once_and_a_long_tool_is_said_once() {
    let s = setup(true);
    s.ask("cherche la météo").await;
    s.at(200).await;
    s.engine.send(EngineEvent::ToolUse(tool_call()));
    s.at(7_000).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (200, Seen::Working),
            (6_000, spoken_notice(true)),
            (7_000, Seen::Closed),
            (7_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

/// A slow tool's sentence, as seen (ADR-0108).
fn slow_notice() -> Seen {
    Seen::Notice {
        text: "Je regarde ton écran.".into(),
        spoken: true,
        of_turn: true,
    }
}

#[tokio::test(start_paused = true)]
async fn a_slow_tool_says_its_sentence_at_once_in_the_waits_place() {
    let s = setup(true);
    s.ask("regarde mon écran").await;
    s.at(200).await;
    s.engine.send(EngineEvent::ToolUse(tool_call()));
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c1"),
        text: "Je regarde ton écran.".into(),
    });
    // The look lasts a minute: neither the 6 s announcement nor a second
    // slow call of the turn says more.
    s.at(30_000).await;
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c2"),
        text: "Je regarde ton écran.".into(),
    });
    s.at(60_000).await;
    s.engine
        .send(EngineEvent::TextDelta("Je vois un mail.".into()));
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (200, Seen::Working),
            (200, slow_notice()),
            (60_000, Seen::Closed),
            (60_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_slow_tool_never_speaks_over_an_answer_under_way() {
    let s = setup(true);
    s.ask("regarde mon écran").await;
    s.at(100).await;
    s.engine.send(EngineEvent::TextDelta("D'accord. ".into()));
    s.at(200).await;
    s.engine.send(EngineEvent::ToolUse(tool_call()));
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c1"),
        text: "Je regarde ton écran.".into(),
    });
    s.at(30_000).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (200, Seen::Working),
            (30_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_slow_tool_is_only_shown_when_the_answers_are_not_spoken() {
    let s = setup(false);
    s.ask("regarde mon écran").await;
    s.at(200).await;
    s.engine.send(EngineEvent::ToolUse(tool_call()));
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c1"),
        text: "Je regarde ton écran.".into(),
    });
    s.at(1_000).await;
    s.engine.send(done(TurnStatus::Done));
    let shown = Seen::Notice {
        text: "Je regarde ton écran.".into(),
        spoken: false,
        of_turn: true,
    };
    assert_eq!(
        s.seen().await,
        [
            (200, Seen::Working),
            (200, shown),
            (1_000, Seen::Closed),
            (1_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_plan_announced_keeps_the_wait_unsaid() {
    let s = setup(true);
    let turn_id = s.ask("supprime a.txt").await;
    s.at(500).await;
    // « Je vais supprimer a.txt, je le fais ? », then the card waits for the user.
    s.bus.publish(
        Some(turn_id),
        plan("p1", "Je vais supprimer a.txt, je le fais ?", true),
    );
    s.at(30_000).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (500, Seen::Working),
            (30_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn only_a_plan_of_this_turn_counts() {
    let s = setup(true);
    s.ask("cherche la météo").await;
    s.at(500).await;
    // Plans of another turn, and of no turn, are not this turn's.
    s.bus.publish(
        Some(TurnId::new("other")),
        plan("p2", "Je vais écrire b.txt, je le fais ?", true),
    );
    s.bus
        .publish(None, plan("p3", "Je vais lire c.txt, je le fais ?", true));
    s.at(1_499).await;
    assert_eq!(s.seen().await, []);
    s.at(6_000).await;
    assert_eq!(
        s.seen().await,
        [(1_500, Seen::Working), (6_000, spoken_notice(true))]
    );
    assert_eq!(s.voice.spoken().len(), 1);
    assert_eq!(s.voice.spoken()[0].1, "Je m'en occupe.");
}

#[tokio::test(start_paused = true)]
async fn a_relay_behind_the_bus_keeps_the_wait_unsaid() {
    let s = setup(true);
    s.ask("cherche la météo").await;
    s.at(500).await;
    // Published with no yield between them: the relay misses some and
    // cannot know whether a plan of its turn was among them.
    for _ in 0..=EVENTS_KEPT {
        s.bus.publish(
            None,
            Event::TurnDelta {
                text: String::new(),
            },
        );
    }
    s.at(10_000).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (500, Seen::Lagged),
            (1_500, Seen::Working),
            (10_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn stop_said_ends_the_timers_with_the_turn() {
    let s = setup(true);
    s.orchestrator.listen().unwrap();
    s.orchestrator
        .try_handle(Command::ListenWake)
        .await
        .unwrap();
    s.ask("cherche la météo").await;
    s.at(1_000).await;
    s.voice.emit(VoiceEvent::Final {
        text: "Jarvis, stop !".into(),
        lang: Lang::Fr,
        speech_start_ms: Some(jarvis_protocol::Timestamp::new(support::NOW_MS)),
        speech_end_ms: jarvis_protocol::Timestamp::new(support::NOW_MS),
    });
    s.at(60_000).await;
    assert_eq!(
        s.seen().await,
        [(1_000, Seen::Ended(TurnStatus::Interrupted))]
    );
}

#[tokio::test(start_paused = true)]
async fn an_interrupted_turn_announces_nothing_more() {
    let s = setup(true);
    let turn_id = s.ask("cherche la météo").await;
    s.at(2_000).await;
    s.orchestrator.interrupt(&turn_id).await.unwrap();
    s.at(60_000).await;
    assert_eq!(
        s.seen().await,
        [
            (1_500, Seen::Working),
            (2_000, Seen::Ended(TurnStatus::Interrupted))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn speech_stop_keeps_the_wait_unsaid() {
    let s = setup(true);
    s.ask("cherche la météo").await;
    s.at(2_000).await;
    s.orchestrator.stop_speech().await;
    s.at(10_000).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (1_500, Seen::Working),
            (10_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn with_the_voice_off_the_wait_is_only_shown() {
    let s = setup(false);
    s.ask("cherche la météo").await;
    s.at(6_001).await;
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (1_500, Seen::Working),
            (6_000, spoken_notice(false)),
            (6_001, Seen::Closed),
            (6_001, Seen::Ended(TurnStatus::Done))
        ]
    );
    assert_eq!(s.voice.spoken(), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn an_interrupted_turn_closes_its_notice() {
    let s = setup(true);
    let turn_id = s.ask("cherche la météo").await;
    s.at(7_000).await;
    s.orchestrator.interrupt(&turn_id).await.unwrap();
    let seen = s.seen().await;
    assert_eq!(
        seen[2..],
        [
            (7_000, Seen::Closed),
            (7_000, Seen::Ended(TurnStatus::Interrupted))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn two_slow_reads_keep_the_wait_notice_open_until_its_own_call_returns() {
    let s = setup(true);
    s.ask("regarde l'écran et cherche").await;
    s.at(200).await;
    // Both reads start before the slow notices arrive: the notice belongs to
    // `c1` by its own call id, not to the last `ToolUse` (`c2`).
    s.engine.send(EngineEvent::ToolUse(tool_call_with_id("c1")));
    s.engine.send(EngineEvent::ToolUse(tool_call_with_id("c2")));
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c1"),
        text: "Je regarde ton écran.".into(),
    });
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c2"),
        text: "Je cherche sur le web.".into(),
    });
    s.at(1_000).await;
    // `c2` finishes first: `c1`'s notice stays open.
    s.engine.send(tool_result("c2"));
    assert_eq!(s.seen().await, [(200, Seen::Working), (200, slow_notice())]);
    s.at(2_000).await;
    // `c1` finishes: its own notice closes now.
    s.engine.send(tool_result("c1"));
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (2_000, Seen::Closed),
            (2_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_second_calls_slow_notice_ignores_the_first_calls_result() {
    let s = setup(true);
    s.ask("regarde l'écran et cherche").await;
    s.at(200).await;
    s.engine.send(EngineEvent::ToolUse(tool_call_with_id("c1")));
    s.engine.send(EngineEvent::ToolUse(tool_call_with_id("c2")));
    s.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c2"),
        text: "Je regarde ton écran.".into(),
    });
    s.at(1_000).await;
    // `c1` finishes first: `c2`'s notice stays open.
    s.engine.send(tool_result("c1"));
    assert_eq!(s.seen().await, [(200, Seen::Working), (200, slow_notice())]);
    s.at(2_000).await;
    // `c2` finishes: its own notice closes now.
    s.engine.send(tool_result("c2"));
    s.engine.send(done(TurnStatus::Done));
    assert_eq!(
        s.seen().await,
        [
            (2_000, Seen::Closed),
            (2_000, Seen::Ended(TurnStatus::Done))
        ]
    );
}
