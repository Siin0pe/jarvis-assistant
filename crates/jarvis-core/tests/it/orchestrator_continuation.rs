//! A spoken request that goes on after a pause that closed it (ADR-0133):
//! the rest is joined to it when the speech resumes before any answer, and
//! is a request of its own otherwise.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::orchestrator as support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use jarvis_core::{Clock, EventBus, Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    Command, EngineEvent, Event, EventEnvelope, Lang, PluginId, Timestamp, ToolCall, ToolCallId,
    TurnId, TurnStatus, UserInput, VoiceEvent, VoiceHealth,
};
use serde_json::json;
use support::{
    DrivenEngine, FakeCards, ManualClock, done, said, setup_engine_clocked, until, wake,
};
use tokio::sync::broadcast;

/// The start of a request, cut in the middle of a word, and its rest.
const START: &str = "Le Bitcoin est à com";
const REST: &str = "bien aujourd'hui";

struct Rig {
    orchestrator: Arc<Orchestrator>,
    events: broadcast::Receiver<EventEnvelope>,
    voice: Arc<MockVoiceLink>,
    engine: Arc<DrivenEngine>,
    clock: Arc<ManualClock>,
    cards: Arc<FakeCards>,
    bus: EventBus,
}

impl Rig {
    /// Awake, with a turn running for [`START`].
    async fn started() -> (Self, TurnId) {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let voice = Arc::new(MockVoiceLink::default());
        let engine = Arc::new(DrivenEngine::default());
        let clock = Arc::new(ManualClock::new());
        let cards = Arc::new(FakeCards::default());
        let orchestrator = setup_engine_clocked(
            engine.clone(),
            voice.clone(),
            bus.clone(),
            true,
            Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
            cards.clone(),
            clock.clone(),
        );
        // Its task goes on once the handle is dropped, until the orchestrator is.
        drop(orchestrator.listen().unwrap());
        wake(&orchestrator, &mut events).await;
        let mut rig = Self {
            orchestrator,
            events,
            voice,
            engine,
            clock,
            cards,
            bus,
        };
        let first = rig.says(START).await;
        assert_eq!(first.1, START);
        (rig, first.0)
    }

    /// Says `text` from now on, and gives the turn it starts with its request.
    async fn says(&mut self, text: &str) -> (TurnId, String) {
        self.says_from(self.clock.now(), text).await
    }

    /// Says `text`, its speech started at `start_ms`.
    async fn says_from(&mut self, start_ms: Timestamp, text: &str) -> (TurnId, String) {
        self.voice.emit(VoiceEvent::Final {
            text: text.to_owned(),
            lang: Lang::Fr,
            speech_start_ms: Some(start_ms),
            speech_end_ms: self.clock.now(),
        });
        let seen = until(&mut self.events, |envelope| {
            matches!(envelope.event, Event::TurnStarted { .. })
        })
        .await;
        let started = seen.last().unwrap();
        let Event::TurnStarted { input, .. } = &started.event else {
            unreachable!("the last event is the one waited for");
        };
        (started.turn_id.clone().unwrap(), input.text().to_owned())
    }

    /// The voice's `event`, handled by the orchestrator when this returns:
    /// its events are handled in order, so the health sent after it comes
    /// out last.
    async fn hears(&mut self, event: VoiceEvent) {
        self.voice.emit(event);
        self.voice.emit(VoiceEvent::Health {
            health: VoiceHealth::NoDevice,
        });
        until(&mut self.events, |envelope| {
            matches!(envelope.event, Event::VoiceHealth { .. })
        })
        .await;
    }

    /// The running turn's engine sends `event`, seen on the bus as `wanted`.
    async fn engine(&mut self, event: EngineEvent, wanted: impl Fn(&Event) -> bool) {
        self.engine.send(event);
        until(&mut self.events, |envelope| wanted(&envelope.event)).await;
    }

    /// `turn` waits on a card, seen by the orchestrator when this returns.
    async fn asks(&mut self, turn: &TurnId) {
        self.cards.ask(&self.bus, turn).await;
    }

    async fn answers(&mut self) {
        let text = EngineEvent::TextDelta("Que veux-tu dire ? ".to_owned());
        self.engine(text, |event| matches!(event, Event::TurnDelta { .. }))
            .await;
    }

    async fn ends(&mut self) {
        self.engine(done(TurnStatus::Done), |event| {
            matches!(event, Event::TurnEnded { .. })
        })
        .await;
    }

    fn status(&self, turn: &TurnId) -> TurnStatus {
        let session = self.orchestrator.session();
        session.turns.iter().find(|t| &t.id == turn).unwrap().status
    }
}

fn timer() -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new("jarvis.clock"),
        label: None,
        summary: None,
        decision: None,
        tool: "clock.timer".to_owned(),
        arguments: json!({}),
    }
}

#[tokio::test]
async fn speech_that_resumes_before_the_answer_goes_on_with_the_request() {
    let (mut rig, first) = Rig::started().await;
    rig.clock.advance(3_000);
    let (_, request) = rig.says(REST).await;
    assert_eq!(request, "Le Bitcoin est à com bien aujourd'hui");
    assert_eq!(rig.status(&first), TurnStatus::Interrupted);

    // The whole request may go on in its turn.
    let (_, request) = rig.says("à Paris").await;
    assert_eq!(request, "Le Bitcoin est à com bien aujourd'hui à Paris");
}

#[tokio::test]
async fn a_request_begun_again_replaces_its_start() {
    let (mut rig, first) = Rig::started().await;
    let again = "Le Bitcoin est à combien aujourd'hui";
    assert_eq!(rig.says(again).await.1, again);
    assert_eq!(rig.status(&first), TurnStatus::Interrupted);
}

#[tokio::test]
async fn words_that_only_accept_a_card_go_on_with_the_request_without_one() {
    for rest in ["d'accord", "ok", "supprime-le"] {
        let (mut rig, _) = Rig::started().await;
        assert_eq!(rig.says(rest).await.1, format!("{START} {rest}"));
    }
}

#[tokio::test]
async fn an_answer_that_comes_while_the_rest_is_said_leaves_it_joined() {
    // Cut by the user's words.
    let (mut rig, _) = Rig::started().await;
    let start = rig.clock.now();
    rig.clock.advance(1);
    rig.answers().await;
    rig.hears(VoiceEvent::BargeIn).await;
    rig.clock.advance(5_000);
    let (_, request) = rig.says_from(start, REST).await;
    assert_eq!(request, "Le Bitcoin est à com bien aujourd'hui");

    // Written to its end already.
    let (mut rig, first) = Rig::started().await;
    let start = rig.clock.now();
    rig.clock.advance(1);
    rig.answers().await;
    rig.ends().await;
    assert_eq!(rig.status(&first), TurnStatus::Done);
    let (_, request) = rig.says_from(start, REST).await;
    assert_eq!(request, "Le Bitcoin est à com bien aujourd'hui");
}

#[tokio::test]
async fn speech_that_starts_too_late_or_after_the_answer_is_a_request_of_its_own() {
    let (mut rig, _) = Rig::started().await;
    rig.clock.advance(3_001);
    assert_eq!(rig.says(REST).await.1, REST);

    let (mut rig, _) = Rig::started().await;
    rig.answers().await;
    assert_eq!(rig.says(REST).await.1, REST);
}

#[tokio::test]
async fn a_cough_before_the_answer_joins_nothing() {
    let (mut rig, _) = Rig::started().await;
    rig.hears(VoiceEvent::SpeechStart).await;
    rig.clock.advance(1_000);
    rig.answers().await;
    rig.hears(VoiceEvent::SpeechStart).await;
    rig.hears(VoiceEvent::BargeIn).await;
    assert_eq!(rig.says(REST).await.1, REST);
}

#[tokio::test]
async fn a_request_whose_tool_ran_is_never_sent_again() {
    let (mut rig, _) = Rig::started().await;
    rig.engine(EngineEvent::ToolUse(timer()), |event| {
        matches!(event, Event::ToolCall { .. })
    })
    .await;
    assert_eq!(rig.says(REST).await.1, REST);
}

#[tokio::test]
async fn a_typed_request_is_not_gone_on_with() {
    let (mut rig, _) = Rig::started().await;
    let typed = UserInput::Text {
        text: "Bonjour".to_owned(),
        attachments: None,
    };
    rig.orchestrator.submit(typed).await.unwrap();
    until(&mut rig.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    assert_eq!(rig.says(REST).await.1, REST);
}

#[tokio::test]
async fn the_name_a_key_a_command_and_a_cut_by_hand_open_a_new_request() {
    let (mut rig, _) = Rig::started().await;
    rig.hears(VoiceEvent::Wake).await;
    assert_eq!(rig.says(REST).await.1, REST);

    let (mut rig, first) = Rig::started().await;
    rig.orchestrator.interrupt(&first).await.unwrap();
    assert_eq!(rig.says(REST).await.1, REST);

    for command in [Command::ListenWake, Command::VoicePtt { pressed: true }] {
        let (mut rig, _) = Rig::started().await;
        rig.orchestrator.try_handle(command).await.unwrap();
        assert_eq!(rig.says(REST).await.1, REST);
    }

    // A direct command is run, never joined, and closes the request.
    let (mut rig, first) = Rig::started().await;
    rig.hears(said("Stop.", Lang::Fr)).await;
    assert_eq!(rig.status(&first), TurnStatus::Interrupted);
    assert_eq!(rig.says(REST).await.1, REST);
}

#[tokio::test]
async fn the_rest_of_the_last_request_without_the_name_is_heard() {
    // The request that follows « Jarvis », then the 3 heard without it: the
    // last one closes the window, its rest is still said to Jarvis.
    let (mut rig, _) = Rig::started().await;
    for _ in 0..3 {
        rig.answers().await;
        rig.ends().await;
        assert_eq!(rig.says(START).await.1, START);
    }
    let (_, request) = rig.says(REST).await;
    assert_eq!(request, "Le Bitcoin est à com bien aujourd'hui");
}

#[tokio::test]
async fn a_step_confirmed_with_no_card_open_goes_on_with_the_request() {
    let rest = "tu peux le supprimer";
    let whole = format!("{START} {rest}");
    let (mut rig, _) = Rig::started().await;
    assert_eq!(rig.says(rest).await.1, whole);

    // The last request without the name, which closes the window.
    let (mut rig, _) = Rig::started().await;
    for _ in 0..3 {
        rig.answers().await;
        rig.ends().await;
        rig.says(START).await;
    }
    assert_eq!(rig.says(rest).await.1, whole);
}

#[tokio::test]
async fn a_rest_begun_before_its_card_goes_on_with_the_request() {
    // « Supprime le fichier notes… de réunion »: the card is for the wrong
    // one.
    for begun_before in [true, false] {
        let (mut rig, first) = Rig::started().await;
        let start = rig.clock.now();
        rig.clock.advance(500);
        rig.asks(&first).await;
        let start = if begun_before { start } else { rig.clock.now() };
        rig.clock.advance(500);
        // A text that comes after the card changes nothing.
        rig.answers().await;
        let (_, request) = rig.says_from(start, REST).await;
        let whole = "Le Bitcoin est à com bien aujourd'hui";
        assert_eq!(request, if begun_before { whole } else { REST });
        assert_eq!(rig.cards.decided(), []);
    }
}

#[tokio::test]
async fn a_request_that_only_loaded_a_tool_is_gone_on_with() {
    let (mut rig, _) = Rig::started().await;
    let load = ToolCall {
        tool: "tools.load".to_owned(),
        ..timer()
    };
    rig.engine(EngineEvent::ToolUse(load), |event| {
        matches!(event, Event::ToolCall { .. })
    })
    .await;
    let (_, request) = rig.says(REST).await;
    assert_eq!(request, "Le Bitcoin est à com bien aujourd'hui");
}

#[tokio::test]
async fn speech_opened_on_jarvis_s_voice_goes_on_with_nothing() {
    // When the user began is not known.
    let (mut rig, _) = Rig::started().await;
    rig.hears(VoiceEvent::Final {
        text: REST.to_owned(),
        lang: Lang::Fr,
        speech_start_ms: None,
        speech_end_ms: rig.clock.now(),
    })
    .await;
    let session = rig.orchestrator.session();
    assert_eq!(session.turns.last().unwrap().input.text(), REST);
}

#[tokio::test]
async fn a_rest_does_not_count_as_a_request_without_the_name() {
    let (mut rig, _) = Rig::started().await;
    for _ in 0..3 {
        rig.says("et").await;
    }
    for _ in 0..3 {
        rig.answers().await;
        rig.ends().await;
        assert_eq!(rig.says(START).await.1, START);
    }
}

#[tokio::test]
async fn a_request_takes_three_rests_at_most() {
    let (mut rig, _) = Rig::started().await;
    for _ in 0..3 {
        rig.says("et").await;
    }
    assert_eq!(rig.says(REST).await.1, REST);
}

#[tokio::test]
async fn a_correction_replaces_the_request_it_takes_back() {
    for correction in [
        "Non, plutôt dans vingt minutes",
        "Euh non, laisse, mets de la musique",
        "En fait à Paris",
        "Attends, cinq minutes",
        "Non, annule.",
        "Non merci.",
        "Hum, non, annule.",
        "Stop, annule.",
        "Stoppe, plutôt dans vingt minutes",
        "Arrête, mets plutôt de la musique",
        "Arrêtez, plutôt dans vingt minutes",
        "Ne le supprime pas.",
        "Tu peux annuler.",
    ] {
        let (mut rig, first) = Rig::started().await;
        assert_eq!(rig.says(correction).await.1, correction);
        assert_eq!(rig.status(&first), TurnStatus::Interrupted);
        // What is taken back stays before the model's eyes.
        assert_eq!(rig.engine.history(), [START]);
    }
    let (mut rig, _) = Rig::started().await;
    let rest = "en faisant attention";
    assert_eq!(rig.says(rest).await.1, format!("{START} {rest}"));
}

#[tokio::test]
async fn the_model_never_reads_the_start_of_a_joined_request() {
    let (mut rig, _) = Rig::started().await;
    rig.says(REST).await;
    assert_eq!(rig.engine.history(), Vec::<String>::new());
    let (_, whole) = rig.says("à Paris").await;
    assert_eq!(rig.engine.history(), Vec::<String>::new());
    // The user still sees each of them.
    assert_eq!(rig.orchestrator.session().turns.len(), 3);

    rig.answers().await;
    rig.ends().await;
    rig.says("Quelle heure est-il ?").await;
    assert_eq!(rig.engine.history(), [whole]);
}

#[tokio::test]
async fn a_rest_whose_request_calls_a_tool_as_it_is_stopped_is_judged_by_itself() {
    // In the window, a request of its own.
    let (mut rig, _) = Rig::started().await;
    rig.engine.last_words(EngineEvent::ToolUse(timer()));
    let (_, request) = rig.says("de").await;
    assert_eq!(request, format!("{START} de"));
    assert_eq!(rig.says(REST).await.1, REST);

    // Outside it, another voice: nothing starts.
    let (mut rig, _) = Rig::started().await;
    for asked in 1..=3 {
        rig.answers().await;
        rig.ends().await;
        if asked == 3 {
            rig.engine.last_words(EngineEvent::ToolUse(timer()));
        }
        rig.says(START).await;
    }
    let turns = rig.orchestrator.session().turns.len();
    rig.hears(said(REST, Lang::Fr)).await;
    assert_eq!(rig.orchestrator.session().turns.len(), turns);
}

/// An engine that does not end when it is stopped may have called a tool: the
/// rest is a request of its own, and does not wait for it.
#[tokio::test(start_paused = true)]
async fn a_rest_whose_request_never_ends_is_judged_by_itself() {
    let (mut rig, _) = Rig::started().await;
    rig.engine.deaf.store(true, Ordering::Relaxed);
    let (_, request) = rig.says("de").await;
    assert_eq!(request, format!("{START} de"));
    assert_eq!(rig.says(REST).await.1, REST);
}
