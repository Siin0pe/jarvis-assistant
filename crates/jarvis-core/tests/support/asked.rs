//! A spoken request whose turn waits on a card, its question handed to the
//! fake voice, on tokio's paused clock. Shared by the test files about
//! answering a card aloud, next to `orchestrator.rs` and `time.rs`.

use std::ops::Range;
use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    AlwaysOffer, Awaits, Command, CommandOutcome, EngineEvent, Event, EventEnvelope, Lang,
    PermissionRequest, PlanId, PlannedCall, PluginId, Timestamp, ToolAsk, ToolCall, ToolCallId,
    ToolEffect, ToolOutcome, ToolPlan, ToolResult, TurnId, TurnStatus, UserDecision, VoiceEvent,
};
use serde_json::json;
use tokio::sync::broadcast::Receiver;
use tokio::task::JoinHandle;

use super::orchestrator::{
    DrivenEngine, FakeCards, ManualClock, NOW_MS, done, setup_engine_clocked, until, wake,
};
use super::time::after;

/// How long after a request the next one is said: well past the last one.
pub(crate) const APART_MS: u64 = 10_000;

/// `text` said in French `ms` after the tests' clock.
pub(crate) fn said_at(text: &str, ms: u64) -> VoiceEvent {
    let at = Timestamp::new(NOW_MS + ms);
    said_during(text, at..at)
}

/// `text` said in French during `speech`.
pub(crate) fn said_during(text: &str, speech: Range<Timestamp>) -> VoiceEvent {
    VoiceEvent::Final {
        text: text.into(),
        lang: Lang::Fr,
        speech_start_ms: Some(speech.start),
        speech_end_ms: speech.end,
    }
}

/// The step a card asks about.
pub(crate) fn plan() -> ToolPlan {
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.files"),
                tool: "files.delete".into(),
                arguments: json!({ "path": "notes.txt" }),
                decision: None,
                summary: None,
                label: None,
            },
            summary: "Supprimer notes.txt".into(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: false,
                leaves: false,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: "Je vais supprimer notes.txt, je le fais ?".into(),
        untrusted_sources: Vec::new(),
    }
}

/// What the engine sends of a turn whose quiz asked its question.
fn quiz_question() -> Vec<EngineEvent> {
    let call_id = ToolCallId::new("q1");
    vec![
        EngineEvent::ToolUse(ToolCall {
            id: call_id.clone(),
            plugin_id: PluginId::new("jarvis.study"),
            tool: "study.quiz_start".into(),
            arguments: json!({}),
            decision: None,
            summary: None,
            label: None,
        }),
        EngineEvent::ToolResult {
            result: ToolResult {
                call_id,
                content: Vec::new(),
                outcome: ToolOutcome::Done,
                undo: None,
                recorded: None,
                awaits: Some(Awaits {
                    tool: "study.quiz_answer".into(),
                    arguments: json!({ "quizId": "q1" }),
                    question: Some("Qui ?".into()),
                }),
                receipt: None,
                names: None,
            },
            duration: None,
        },
    ]
}

/// A spoken request whose turn waits on a card, its question handed to the
/// voice.
pub(crate) struct Asked {
    /// Kept alive to the end: dropping the orchestrator cancels its turn.
    pub(crate) orchestrator: Arc<Orchestrator>,
    /// The time the core reads; it stands still unless a test moves it.
    pub(crate) clock: Arc<ManualClock>,
    _listener: JoinHandle<()>,
    pub(crate) bus: EventBus,
    pub(crate) voice: Arc<MockVoiceLink>,
    pub(crate) cards: Arc<FakeCards>,
    pub(crate) engine: Arc<DrivenEngine>,
    sessions: Arc<SessionManager>,
    pub(crate) events: Receiver<EventEnvelope>,
    pub(crate) turn_id: TurnId,
}

impl Asked {
    pub(crate) async fn start(voice_output: bool) -> Self {
        Self::after_turns(Vec::new(), voice_output).await
    }

    /// The same, after `earlier` requests, the first said with « Jarvis ».
    pub(crate) async fn after_requests(earlier: usize, voice_output: bool) -> Self {
        Self::after_turns(vec![Vec::new(); earlier], voice_output).await
    }

    /// The same, after a turn whose quiz waits for the user's answer.
    pub(crate) async fn during_a_quiz() -> Self {
        Self::after_turns(vec![quiz_question()], true).await
    }

    /// The same, one request later: the quiz's question was said again.
    pub(crate) async fn later_in_a_quiz() -> Self {
        Self::after_turns(vec![quiz_question(), Vec::new()], true).await
    }

    /// The same, after one request for each of `earlier`, the events of its
    /// turn.
    async fn after_turns(earlier: Vec<Vec<EngineEvent>>, voice_output: bool) -> Self {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let voice = Arc::new(MockVoiceLink::default());
        let cards = Arc::new(FakeCards::default());
        let engine = Arc::new(DrivenEngine::default());
        let clock = Arc::new(ManualClock::new());
        let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
        let orchestrator = setup_engine_clocked(
            engine.clone(),
            voice.clone(),
            bus.clone(),
            voice_output,
            sessions.clone(),
            cards.clone(),
            clock.clone(),
        );
        let listener = orchestrator.listen().unwrap();
        wake(&orchestrator, &mut events).await;
        let mut at_ms = 0;
        for turn in earlier {
            voice.emit(said_at("Quelle heure est-il ?", at_ms));
            at_ms += APART_MS;
            after(0).await;
            for event in turn {
                engine.send(event);
            }
            engine.send(done(TurnStatus::Done));
            after(0).await;
        }
        while events.try_recv().is_ok() {}
        voice.emit(said_at("Supprime le fichier notes.txt.", at_ms));
        let started = until(&mut events, |envelope| {
            matches!(envelope.event, Event::TurnStarted { .. })
        })
        .await;
        let turn_id = started.last().unwrap().turn_id.clone().unwrap();
        cards.open(turn_id.clone());
        *cards.pending.lock() = vec![PermissionRequest::new(plan())];
        bus.publish(Some(turn_id.clone()), Event::ToolPlan { plan: plan() });
        after(0).await;
        Self {
            orchestrator,
            clock,
            _listener: listener,
            bus,
            voice,
            cards,
            engine,
            sessions,
            events,
            turn_id,
        }
    }

    /// Whether a plugin still waits for the user's answer, as recorded.
    pub(crate) async fn quiz_waits(&self) -> bool {
        let id = self.orchestrator.session_id().unwrap();
        let session = self.sessions.load(id).await.unwrap().unwrap();
        session
            .turns
            .iter()
            .flat_map(|turn| &turn.tool_results)
            .any(|result| result.awaits.is_some())
    }

    /// The id the voice says the question under.
    pub(crate) fn question(&self) -> TurnId {
        let spoken = self.voice.spoken();
        assert_eq!(spoken.len(), 1, "{spoken:?}");
        assert_eq!(spoken[0].1, plan().announcement);
        spoken[0].0.clone()
    }

    /// The voice sends `event`, and the core handles it.
    pub(crate) async fn hears(&self, event: VoiceEvent) {
        self.voice.emit(event);
        after(0).await;
    }

    /// The question starts sounding `ms` after the last event.
    pub(crate) async fn sounds(&self, ms: u64) {
        after(ms).await;
        let turn_id = self.question();
        self.hears(VoiceEvent::TtsStarted { turn_id }).await;
    }

    /// `command` is accepted.
    pub(crate) async fn takes(&self, command: Command) {
        assert_eq!(
            self.orchestrator.try_handle(command).await,
            Ok(CommandOutcome::Accepted)
        );
        after(0).await;
    }

    /// The question's last sample went out.
    pub(crate) async fn is_silent(&self) {
        let turn_id = self.question();
        self.hears(VoiceEvent::TtsEnded { turn_id }).await;
    }

    /// The card closes on « oui », said or clicked: the gate tells the bus.
    pub(crate) async fn closes(&self) {
        self.cards.pending.lock().clear();
        self.bus.publish(
            Some(self.turn_id.clone()),
            Event::PermissionDecision {
                plan_id: plan().id,
                decision: UserDecision::AllowOnce,
                rejected: Vec::new(),
            },
        );
        after(0).await;
    }

    /// The next step of the turn asks on a card of its own.
    pub(crate) async fn asks_again(&self) {
        let plan = ToolPlan {
            id: PlanId::new("p2"),
            ..plan()
        };
        self.cards.open(self.turn_id.clone());
        *self.cards.pending.lock() = vec![PermissionRequest::new(plan.clone())];
        self.bus
            .publish(Some(self.turn_id.clone()), Event::ToolPlan { plan });
        after(0).await;
    }

    pub(crate) fn refused(&self, words: &str) {
        assert_eq!(
            self.cards.decided(),
            [(self.turn_id.clone(), UserDecision::Deny)],
            "{words}"
        );
    }

    /// The events published since the last call.
    pub(crate) fn seen(&mut self) -> Vec<EventEnvelope> {
        std::iter::from_fn(|| self.events.try_recv().ok()).collect()
    }

    pub(crate) fn accepted(&self) {
        assert_eq!(
            self.cards.decided(),
            [(self.turn_id.clone(), UserDecision::AllowOnce)]
        );
    }
}

pub(crate) fn ended(events: &[EventEnvelope], turn_id: &TurnId) -> bool {
    events.iter().any(|envelope| {
        envelope.turn_id.as_ref() == Some(turn_id)
            && matches!(
                envelope.event,
                Event::TurnEnded {
                    status: TurnStatus::Interrupted,
                    ..
                }
            )
    })
}

/// `text`, said before the card opened, its transcript still to come.
pub(crate) fn said_earlier(text: &str) -> VoiceEvent {
    let at = Timestamp::new(NOW_MS - 1);
    said_during(text, at..at)
}

/// `text`, begun before the card opened and ended after.
pub(crate) fn said_around(text: &str) -> VoiceEvent {
    said_during(text, Timestamp::new(NOW_MS - 1)..Timestamp::new(NOW_MS + 1))
}
