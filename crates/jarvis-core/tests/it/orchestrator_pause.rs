//! A pause the model judged, by the short intent request or `listen.pause`:
//! Jarvis falls silent and listening pauses, while the turn it is said over
//! goes on in writing (ADR-0245).

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::sync::Arc;

use fakes::{Answer, FakeTools, finished, text};
use jarvis_core::{EventBus, Orchestrator};
use jarvis_protocol::mock::{MockSpeechJudge, MockVoiceLink};
use jarvis_protocol::{
    AlwaysOffer, Command, CommandOutcome, EngineEvent, Event, EventEnvelope, FinishReason, Lang,
    ListenState, PlanId, PlannedCall, PluginId, RequestedToolCall, SpokenIntent, ToolAsk, ToolCall,
    ToolCallId, ToolEffect, ToolPlan, TurnId, TurnStatus, VoiceEvent,
};
use serde_json::json;
use support::{
    DrivenEngine, ask, done, eventually, said, setup, setup_engine_judged, spoken_turn, until,
    until_ended, wake,
};
use tokio::sync::broadcast::Receiver;
use tokio::task::JoinHandle;

const FIRST: &str = "Il était une fois un roi.";
const REST: &str = "Il eut trois enfants.";

/// A turn whose first sentence the voice says, and the judge of the next
/// sentence heard.
struct Telling {
    engine: Arc<DrivenEngine>,
    orchestrator: Arc<Orchestrator>,
    bus: EventBus,
    events: Receiver<EventEnvelope>,
    voice: Arc<MockVoiceLink>,
    judge: Arc<MockSpeechJudge>,
    turn: TurnId,
    _listener: JoinHandle<()>,
}

async fn telling() -> Telling {
    let t = asked().await;
    t.engine.send(EngineEvent::TextDelta(format!("{FIRST}\n")));
    eventually(|| !t.voice.spoken().is_empty()).await;
    t
}

/// The same turn before it wrote anything.
async fn asked() -> Telling {
    let engine = Arc::new(DrivenEngine::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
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
    let turn = orchestrator
        .submit(ask("raconte une histoire"))
        .await
        .unwrap();
    Telling {
        engine,
        orchestrator,
        bus,
        events,
        voice,
        judge,
        turn,
        _listener: listener,
    }
}

impl Telling {
    /// Says a sentence the judge takes for a pause, and waits for it.
    async fn pause(&self) {
        self.judge.queue(Some(SpokenIntent::Pause));
        self.voice.emit(said("Laisse-moi tranquille.", Lang::Fr));
        eventually(|| self.orchestrator.listen_state() == ListenState::Paused).await;
    }

    fn spoken(&self) -> Vec<String> {
        self.voice
            .spoken()
            .into_iter()
            .map(|(_, text, _)| text)
            .collect()
    }
}

#[tokio::test]
async fn a_judged_pause_silences_the_answer_which_goes_on_in_writing() {
    let mut t = telling().await;
    let stops = t.voice.stops();
    let conversation = t.orchestrator.session().id;

    t.pause().await;
    assert!(t.voice.stops() > stops, "the voice is cut");
    assert_eq!(t.orchestrator.active_turn(), Some(t.turn.clone()));
    let started = t.voice.started();
    assert_eq!(
        started.iter().filter(|turn| **turn == t.turn).count(),
        2,
        "a stop heard is still for this turn"
    );

    // « Jarvis » takes the conversation up again; the turn stays silent.
    assert_eq!(
        t.orchestrator.try_handle(Command::ListenWake).await,
        Ok(CommandOutcome::Accepted)
    );
    t.engine.send(EngineEvent::TextDelta(format!("{REST}\n")));
    t.engine.send(done(TurnStatus::Done));
    let events = until_ended(&mut t.events, &t.turn).await;

    assert_eq!(t.spoken(), [FIRST]);
    assert!(t.voice.ended().contains(&t.turn), "the voice is released");
    assert!(
        events
            .iter()
            .any(|envelope| envelope.event == Event::SpeechSentence { end: None }),
        "the answer shows whole"
    );
    assert!(
        !events
            .iter()
            .any(|envelope| matches!(envelope.event, Event::Notice { .. })),
        "no phrase of Jarvis's"
    );
    assert!(matches!(
        events.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Done,
            ..
        }
    ));
    let session = t.orchestrator.session();
    assert_eq!(session.id, conversation);
    assert_eq!(
        session.turns.last().unwrap().output,
        format!("{FIRST}\n{REST}\n")
    );
}

/// A plan that asks on a card.
fn deletion() -> ToolPlan {
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.delete".into(),
        arguments: json!({ "path": "a.txt" }),
        decision: None,
        summary: None,
        label: None,
    };
    ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![PlannedCall {
            call,
            summary: "supprimer a.txt".into(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Never,
            },
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: "Je vais supprimer a.txt.".into(),
        untrusted_sources: Vec::new(),
    }
}

#[tokio::test]
async fn a_card_of_a_paused_turn_is_not_asked_aloud() {
    let mut t = telling().await;
    t.pause().await;

    t.bus
        .publish(Some(t.turn.clone()), Event::ToolPlan { plan: deletion() });
    until(&mut t.events, |envelope| {
        envelope.event == Event::TurnWorking
    })
    .await;
    t.engine.send(done(TurnStatus::Done));
    until_ended(&mut t.events, &t.turn).await;

    assert_eq!(t.spoken(), [FIRST]);
}

#[tokio::test]
async fn a_question_on_its_way_to_the_voice_is_cut_by_the_pause() {
    let t = telling().await;
    t.voice.hold_speech();
    t.bus
        .publish(Some(t.turn.clone()), Event::ToolPlan { plan: deletion() });
    eventually(|| t.voice.speech_held()).await;
    t.pause().await;
    let stops = t.voice.stops();

    t.voice.release_speech();

    eventually(|| t.voice.stops() > stops).await;
}

#[tokio::test]
async fn a_slow_tool_of_a_paused_turn_is_only_shown() {
    let mut t = asked().await;
    t.pause().await;

    t.engine.send(EngineEvent::ToolSlow {
        call_id: ToolCallId::new("c1"),
        text: "Je lis le fichier.".to_owned(),
    });

    let events = until(&mut t.events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    assert!(matches!(
        &events.last().unwrap().event,
        Event::Notice { notice } if !notice.spoken
    ));
}

#[tokio::test]
async fn a_judged_pause_cuts_the_end_of_an_answer_still_playing() {
    let mut t = telling().await;
    t.voice.emit(VoiceEvent::TtsStarted {
        turn_id: t.turn.clone(),
    });
    t.engine.send(done(TurnStatus::Done));
    until_ended(&mut t.events, &t.turn).await;
    let stops = t.voice.stops();

    t.pause().await;
    assert!(t.voice.stops() > stops, "the voice is cut");
}

/// `listen.pause` after `words`, which no sentence end follows.
fn says_then_pauses(words: &str) -> Answer {
    let mut events = text(&[words]);
    events.push(finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: "listen.pause".to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    Answer::Events(events)
}

#[tokio::test]
async fn words_the_voice_did_not_take_yet_are_not_said_once_the_model_pauses() {
    let mut s = setup(
        vec![says_then_pauses("D'accord")],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    spoken_turn(&mut s, "Laisse-moi tranquille.", Lang::Fr).await;

    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    assert!(s.voice.spoken().is_empty(), "{:?}", s.voice.spoken());
    assert_eq!(s.orchestrator.session().turns[0].output, "D'accord");
}

#[tokio::test]
async fn a_typed_pause_cuts_the_answer_being_said_at_once() {
    let mut s = setup(
        vec![
            Answer::Hang(text(&["Il était une fois un roi.\n"])),
            says_then_pauses(""),
        ],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let conversation = s.orchestrator.session().id;
    s.orchestrator
        .submit(ask("raconte une histoire"))
        .await
        .unwrap();
    eventually(|| !s.voice.spoken().is_empty()).await;
    let stops = s.voice.stops();

    let pause = s
        .orchestrator
        .submit(ask("Laisse-moi tranquille"))
        .await
        .unwrap();
    assert!(s.voice.stops() > stops, "cut before the model answers");
    until_ended(&mut s.events, &pause).await;

    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    assert_eq!(s.orchestrator.session().id, conversation);
    assert_eq!(s.voice.spoken().len(), 1);
}
