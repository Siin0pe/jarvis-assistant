//! Answering a card aloud, on the fake voice and tokio's paused clock: the
//! question's end opens a window while the turn waits, and the user's words
//! over the question, or after it, cut the voice and never the card they
//! answer (ADR-0130).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;
#[path = "support/time.rs"]
mod time;

use std::sync::Arc;

use jarvis_core::{EventBus, Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    AlwaysOffer, Command, CommandOutcome, Event, EventEnvelope, Lang, PermissionReason,
    PermissionRequest, PlanId, PlannedCall, PluginId, Timestamp, ToolCall, ToolCallId, ToolPlan,
    TurnId, TurnStatus, UserDecision, UserInput, VoiceEvent,
};
use serde_json::json;
use support::{DrivenEngine, FakeCards, NOW_MS, done, said, setup_engine_with_cards, until, wake};
use time::after;
use tokio::sync::broadcast::Receiver;
use tokio::task::JoinHandle;

/// The step a card asks about.
fn plan() -> ToolPlan {
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.files"),
                tool: "files.delete".into(),
                arguments: json!({ "path": "Vacances" }),
                decision: None,
                summary: None,
                label: None,
            },
            summary: "Supprimer Vacances et tout ce qu'il contient".into(),
            read_only: false,
            reason: Some(PermissionReason::DeleteFolder),
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
        }],
        announcement: "Je vais supprimer Vacances et tout ce qu'il contient, d'accord ?".into(),
        untrusted_sources: Vec::new(),
    }
}

/// A spoken request whose turn waits on a card, its question handed to the
/// voice.
struct Asked {
    /// Kept alive to the end: dropping the orchestrator cancels its turn.
    orchestrator: Arc<Orchestrator>,
    _listener: JoinHandle<()>,
    bus: EventBus,
    voice: Arc<MockVoiceLink>,
    cards: Arc<FakeCards>,
    events: Receiver<EventEnvelope>,
    turn_id: TurnId,
}

impl Asked {
    async fn start(voice_output: bool) -> Self {
        Self::after_requests(0, voice_output).await
    }

    /// The same, after `earlier` requests, the first said with « Jarvis ».
    async fn after_requests(earlier: usize, voice_output: bool) -> Self {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let voice = Arc::new(MockVoiceLink::default());
        let cards = Arc::new(FakeCards::default());
        let engine = Arc::new(DrivenEngine::default());
        let orchestrator = setup_engine_with_cards(
            engine.clone(),
            voice.clone(),
            bus.clone(),
            voice_output,
            Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
            cards.clone(),
        );
        let listener = orchestrator.listen().unwrap();
        wake(&orchestrator, &mut events).await;
        for _ in 0..earlier {
            voice.emit(said("Quelle heure est-il ?", Lang::Fr));
            after(0).await;
            engine.send(done(TurnStatus::Done));
            after(0).await;
        }
        while events.try_recv().is_ok() {}
        voice.emit(said("Supprime le dossier Vacances.", Lang::Fr));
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
            _listener: listener,
            bus,
            voice,
            cards,
            events,
            turn_id,
        }
    }

    /// The id the voice says the question under.
    fn question(&self) -> TurnId {
        let spoken = self.voice.spoken();
        assert_eq!(spoken.len(), 1, "{spoken:?}");
        assert_eq!(spoken[0].1, plan().announcement);
        spoken[0].0.clone()
    }

    /// The voice sends `event`, and the core handles it.
    async fn hears(&self, event: VoiceEvent) {
        self.voice.emit(event);
        after(0).await;
    }

    /// The question starts sounding `ms` after the last event.
    async fn sounds(&self, ms: u64) {
        after(ms).await;
        let turn_id = self.question();
        self.hears(VoiceEvent::TtsStarted { turn_id }).await;
    }

    /// The question's last sample went out.
    async fn is_silent(&self) {
        let turn_id = self.question();
        self.hears(VoiceEvent::TtsEnded { turn_id }).await;
    }

    /// The card closes on « oui », said or clicked: the gate tells the bus.
    async fn closes(&self) {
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

    fn refused(&self, words: &str) {
        assert_eq!(
            self.cards.decided(),
            [(self.turn_id.clone(), UserDecision::Deny)],
            "{words}"
        );
    }

    /// The events published since the last call.
    fn seen(&mut self) -> Vec<EventEnvelope> {
        std::iter::from_fn(|| self.events.try_recv().ok()).collect()
    }

    fn accepted(&self) {
        assert_eq!(
            self.cards.decided(),
            [(self.turn_id.clone(), UserDecision::AllowOnce)]
        );
    }
}

fn ended(events: &[EventEnvelope], turn_id: &TurnId) -> bool {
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

#[tokio::test(start_paused = true)]
async fn words_over_the_question_answer_its_card() {
    for words in ["Oui, supprime-le.", "Euh, oui, supprime.", "Oui."] {
        let mut s = Asked::start(true).await;
        s.sounds(2_000).await;
        // The voice hears the user's first words, then the whole sentence.
        s.hears(VoiceEvent::BargeIn).await;
        assert!(s.voice.stops() >= 1, "Jarvis is silent at once");
        s.hears(said(words, Lang::Fr)).await;
        s.accepted();
        let turn_id = s.turn_id.clone();
        assert!(!ended(&s.seen(), &turn_id), "the turn goes on");
    }
}

#[tokio::test(start_paused = true)]
async fn the_question_said_opens_a_window_for_its_answer() {
    let s = Asked::start(true).await;
    // Its end is reported while the turn waits.
    assert_eq!(s.voice.ended(), [s.question()]);
    // The window the wake opened (8 s) is long closed.
    s.sounds(6_000).await;
    after(4_000).await;
    s.is_silent().await;
    // The user reads the card, and the room talks meanwhile.
    after(50_000).await;
    s.hears(said("Il fait beau à Paris aujourd'hui.", Lang::Fr))
        .await;
    after(9_000).await;
    s.hears(VoiceEvent::SpeechStart).await;
    s.hears(said("Oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_question_only_shown_opens_a_window_too() {
    let s = Asked::start(false).await;
    assert_eq!(s.voice.spoken(), []);
    after(59_000).await;
    s.hears(said("Oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn only_a_question_said_whole_counts_as_heard() {
    // After text from outside, the card asks for it (ADR-0106).
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), [plan().id]);

    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.hears(VoiceEvent::BargeIn).await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), []);
}

#[tokio::test(start_paused = true)]
async fn other_words_over_the_question_end_the_turn_and_accept_nothing() {
    for words in ["Stop.", "Non attends, quelle heure est-il ?"] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.hears(VoiceEvent::BargeIn).await;
        s.hears(said(words, Lang::Fr)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let turn_id = s.turn_id.clone();
        let seen = s.seen();
        assert!(ended(&seen, &turn_id), "{words}: {seen:?}");
        let asked = seen.iter().any(|envelope| {
            matches!(&envelope.event, Event::TurnStarted { input: UserInput::Voice { text, .. } } if text == words)
        });
        assert_eq!(asked, words != "Stop.", "{words}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_question_is_the_first_word_heard_of_its_turn() {
    let mut s = Asked::start(true).await;
    s.seen();
    s.sounds(500).await;
    let first = s
        .seen()
        .into_iter()
        .find(|envelope| matches!(envelope.event, Event::TurnFirstWord { .. }))
        .expect("the first word is measured");
    assert_eq!(first.turn_id, Some(s.turn_id.clone()));
}

#[tokio::test(start_paused = true)]
async fn the_last_request_without_the_name_has_its_card_answered_too() {
    // An answer to it opens no window: only its question does.
    let s = Asked::after_requests(3, true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Il fait beau à Paris aujourd'hui.", Lang::Fr))
        .await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said("Euh, oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
}

/// `text`, said before the card opened, its transcript still to come.
fn said_earlier(text: &str) -> VoiceEvent {
    let at = Timestamp::new(NOW_MS - 1);
    VoiceEvent::Final {
        text: text.into(),
        lang: Lang::Fr,
        speech_end_ms: at,
    }
}

#[tokio::test(start_paused = true)]
async fn a_yes_said_before_the_card_opened_is_for_another_one() {
    for words in ["Oui !", "Oui, supprime-le."] {
        let mut s = Asked::start(true).await;
        s.hears(said_earlier(words)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let turn_id = s.turn_id.clone();
        assert!(!ended(&s.seen(), &turn_id), "{words}: the card still waits");
        s.hears(said("Oui.", Lang::Fr)).await;
        s.accepted();
    }
    // A refusal is taken whenever it was said.
    let s = Asked::start(true).await;
    s.hears(said_earlier("Non.")).await;
    s.refused("Non.");
}

#[tokio::test(start_paused = true)]
async fn a_remark_after_the_answer_leaves_the_approved_step_alone() {
    // The card is answered once its question is said.
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
    s.closes().await;
    s.hears(said("On mange à quelle heure ?", Lang::Fr)).await;
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id));

    // It is clicked while the question is said, whose end comes after.
    let mut s = Asked::start(true).await;
    s.sounds(9_000).await;
    s.closes().await;
    s.is_silent().await;
    s.hears(said("On mange à quelle heure ?", Lang::Fr)).await;
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id));
    // « stop » still ends it.
    s.hears(said("Stop.", Lang::Fr)).await;
    assert!(ended(&s.seen(), &turn_id));
}

#[tokio::test(start_paused = true)]
async fn a_short_refusal_closes_the_card_however_late() {
    for words in [
        "Annule.",
        "Non, laisse.",
        "Ouais non laisse.",
        "Oui mais non.",
        "Laisse tomber.",
        "Never mind.",
        "Non, ne le supprime pas.",
    ] {
        for late in [0, 50_000] {
            let mut s = Asked::start(true).await;
            s.sounds(500).await;
            s.is_silent().await;
            after(late).await;
            s.hears(said(words, Lang::Fr)).await;
            s.refused(words);
            let turn_id = s.turn_id.clone();
            assert!(!ended(&s.seen(), &turn_id), "{words}: the turn answers");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn thanks_over_a_card_leaves_it_open_and_heard() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Merci.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
}

/// The step of « Annuler un rappel ? ».
fn cancels_a_reminder() -> ToolPlan {
    let mut plan = plan();
    plan.calls[0].summary = "Annuler le rappel « pain »".into();
    plan.calls[0].reason = None;
    plan
}

#[tokio::test(start_paused = true)]
async fn cancel_alone_decides_nothing_on_a_card_that_cancels() {
    let mut s = Asked::start(true).await;
    *s.cards.pending.lock() = vec![PermissionRequest::new(cancels_a_reminder())];
    s.hears(said("Annule.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    let seen = s.seen();
    assert!(!ended(&seen, &turn_id));
    assert!(
        seen.iter()
            .any(|envelope| matches!(&envelope.event, Event::Notice { notice } if notice.text.contains("pas compris"))),
        "{seen:?}"
    );
    s.hears(said("Euh, oui, annule.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_refusal_typed_closes_the_card_too() {
    let s = Asked::start(false).await;
    let typed = Command::TurnSubmit {
        text: "laisse tomber".into(),
    };
    assert_eq!(
        s.orchestrator.try_handle(typed).await,
        Ok(CommandOutcome::Accepted)
    );
    s.refused("laisse tomber");
}
