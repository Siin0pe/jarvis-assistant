//! The direct commands said aloud, run by the orchestrator, with
//! the mock voice and a scripted or driven engine: « oui » and « non » answer
//! the running turn's card; any other phrase, and any text typed, goes to the
//! model.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::sync::Arc;

use fakes::{FakeTools, says, text_of};
use jarvis_core::{EventBus, Orchestrator, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    AlwaysOffer, ChatMessage, Command, CommandOutcome, Event, EventEnvelope, Lang, ListenState,
    PermissionRequest, PlanId, PlannedCall, PluginId, ToolAsk, ToolCall, ToolCallId, ToolEffect,
    ToolPlan, TurnStatus, UserDecision, UserInput, VoiceEvent, VoiceHealth,
};
use support::{
    DrivenEngine, FakeCards, ask, done, eventually, next, said, setup, setup_engine_with_cards,
    spoken_turn, until, until_ended, wake,
};
use tokio::sync::broadcast;

#[tokio::test]
async fn a_phrase_about_the_answer_or_jarvis_is_asked_to_the_model_with_the_last_answer() {
    for (phrase, lang) in [
        ("Jarvis, répète.", Lang::Fr),
        ("Jarvis, plus court.", Lang::Fr),
        ("Jarvis, es-tu là ?", Lang::Fr),
        ("Jarvis, repeat.", Lang::En),
        ("Jarvis, shorter.", Lang::En),
        ("Jarvis, are you there?", Lang::En),
    ] {
        let answers = (0..3).map(|_| says(&["Il fait beau."])).collect();
        let mut s = setup(answers, FakeTools::new(&[]), true);
        let _listener = s.orchestrator.listen().unwrap();
        wake(&s.orchestrator, &mut s.events).await;
        spoken_turn(&mut s, "Quel temps fait-il ?", Lang::Fr).await;

        spoken_turn(&mut s, phrase, lang).await;
        let typed = s.orchestrator.submit(ask(phrase)).await.unwrap();
        until_ended(&mut s.events, &typed).await;

        let requests = s.model.requests();
        assert_eq!(requests.len(), 3, "{phrase}");
        for request in &requests[1..] {
            let messages = &request.messages;
            assert!(messages.iter().any(|m| text_of(m) == "Il fait beau."));
            let asked = messages
                .iter()
                .rfind(|m| matches!(m, ChatMessage::User(_)))
                .map(text_of);
            assert_eq!(asked.as_deref(), Some(phrase));
        }
    }
}

/// An orchestrator over a driven engine, with fake cards, voice off, and
/// what a test drives or reads.
type Driven = (
    Arc<Orchestrator>,
    broadcast::Receiver<EventEnvelope>,
    Arc<MockVoiceLink>,
    Arc<DrivenEngine>,
    Arc<FakeCards>,
    EventBus,
);

/// [`Driven`], built.
fn driven() -> Driven {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let engine = Arc::new(DrivenEngine::default());
    let cards = Arc::new(FakeCards::default());
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let orchestrator = setup_engine_with_cards(
        engine.clone(),
        voice.clone(),
        bus.clone(),
        false,
        sessions,
        cards.clone(),
    );
    (orchestrator, events, voice, engine, cards, bus)
}

#[tokio::test]
async fn oui_and_non_answer_the_card_of_the_running_turn() {
    let (orchestrator, mut events, voice, engine, cards, bus) = driven();
    let _listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;

    for (word, decision) in [
        ("Oui.", UserDecision::AllowOnce),
        ("Non !", UserDecision::Deny),
    ] {
        voice.emit(said("Supprime a.txt.", Lang::Fr));
        let turn_id = next(&mut events).await.turn_id.unwrap();
        cards.ask(&bus, &turn_id).await;
        voice.emit(said(word, Lang::Fr));
        eventually(|| cards.decided().last() == Some(&(turn_id.clone(), decision))).await;
        // The answer started no turn: the same one goes on.
        engine.send(done(TurnStatus::Done));
        let seen = until_ended(&mut events, &turn_id).await;
        assert!(
            seen.iter()
                .all(|envelope| !matches!(envelope.event, Event::TurnStarted { .. })),
            "{seen:?}"
        );
    }
    assert_eq!(orchestrator.session().turns.len(), 2);
}

#[tokio::test]
async fn oui_answers_the_card_with_the_plans_jarvis_said_aloud() {
    // A card after text from outside takes a spoken « oui » only for the
    // step the user heard (ADR-0106): the core tells the cards which plans
    // the voice said.
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let engine = Arc::new(DrivenEngine::default());
    let cards = Arc::new(FakeCards::default());
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let orchestrator = setup_engine_with_cards(
        engine.clone(),
        voice.clone(),
        bus.clone(),
        true,
        sessions,
        cards.clone(),
    );
    let _listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    voice.emit(said("Remplace le texte sélectionné.", Lang::Fr));
    let started = until(&mut events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    let turn_id = started.last().unwrap().turn_id.clone().unwrap();
    let announcement = "Je vais remplacer « hello » par « Bonjour », je le fais ?";
    let plan = ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.writing"),
                tool: "writing.replace_selection".to_owned(),
                arguments: serde_json::json!({}),
                decision: None,
                summary: None,
                label: None,
            },
            summary: "remplacer « hello » par « Bonjour »".to_owned(),
            read_only: false,
            reason: None,
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Default,
            },
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Never,
            connection: None,
        }],
        announcement: announcement.to_owned(),
        untrusted_sources: vec!["writing.get_selection".to_owned()],
    };
    bus.publish(
        Some(turn_id.clone()),
        Event::ToolPlan { plan: plan.clone() },
    );
    eventually(|| {
        voice
            .spoken()
            .iter()
            .any(|(_, text, _)| text.as_str() == announcement)
    })
    .await;
    cards.open(turn_id.clone());
    *cards.pending.lock() = vec![PermissionRequest::new(plan)];
    let question = voice.spoken().last().unwrap().0.clone();
    voice.emit(VoiceEvent::TtsStarted {
        turn_id: question.clone(),
    });
    voice.emit(VoiceEvent::TtsEnded { turn_id: question });
    voice.emit(said("Oui.", Lang::Fr));
    eventually(|| cards.decided().last() == Some(&(turn_id.clone(), UserDecision::AllowOnce)))
        .await;
    assert_eq!(*cards.heard.lock(), [PlanId::new("p1")]);
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &turn_id).await;
}

#[tokio::test]
async fn oui_with_no_card_open_goes_to_the_model() {
    let (orchestrator, mut events, voice, _engine, cards, _bus) = driven();
    let _listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    voice.emit(said("Oui.", Lang::Fr));
    assert_eq!(
        next(&mut events).await.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: "Oui.".into(),
                lang: Lang::Fr
            },
            lang: Lang::Fr,
        }
    );
    assert_eq!(cards.decided(), Vec::new());
}

#[tokio::test]
async fn a_pause_from_the_screen_pauses_listening() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    s.orchestrator
        .try_handle(Command::ListenPause)
        .await
        .unwrap();
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Paused
        }
    );
}

#[tokio::test]
async fn a_request_taken_back_with_no_card_open_is_cut() {
    // « Mets un minuteur de dix minutes. » « Non, annule. »
    for words in ["Non, annule.", "Non merci.", "Annule."] {
        let (orchestrator, mut events, voice, _engine, _cards, _bus) = driven();
        let _listener = orchestrator.listen().unwrap();
        wake(&orchestrator, &mut events).await;
        voice.emit(said("Mets un minuteur de dix minutes.", Lang::Fr));
        let turn_id = next(&mut events).await.turn_id.unwrap();
        voice.emit(said(words, Lang::Fr));
        let seen = until_ended(&mut events, &turn_id).await;
        assert!(
            matches!(
                seen.last().unwrap().event,
                Event::TurnEnded {
                    status: TurnStatus::Interrupted,
                    ..
                }
            ),
            "{words}: {seen:?}"
        );
        let next = next(&mut events).await;
        assert!(
            matches!(
                &next.event,
                Event::TurnStarted { input: UserInput::Voice { text, .. }, .. } if text == words
            ),
            "{words}: {next:?}"
        );
    }
}

#[tokio::test]
async fn oui_while_a_turn_runs_with_no_card_is_ignored() {
    let (orchestrator, mut events, voice, engine, cards, _bus) = driven();
    let _listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    voice.emit(said("Supprime a.txt.", Lang::Fr));
    let turn_id = next(&mut events).await.turn_id.unwrap();
    voice.emit(said("Oui.", Lang::Fr));
    // The voice's events are handled in order: this one comes after it.
    voice.emit(VoiceEvent::Health {
        health: VoiceHealth::NoDevice,
    });
    until(&mut events, |envelope| {
        matches!(envelope.event, Event::VoiceHealth { .. })
    })
    .await;
    engine.send(done(TurnStatus::Done));
    let seen = until_ended(&mut events, &turn_id).await;
    assert!(
        seen.iter()
            .all(|envelope| !matches!(envelope.event, Event::TurnStarted { .. })),
        "{seen:?}"
    );
    assert_eq!(cards.decided(), Vec::new());
    assert_eq!(orchestrator.session().turns.len(), 1);
}

/// A phrase that once acted without the model: it starts a turn like any
/// other, leaves the conversation open and the voice as it was.
#[tokio::test]
async fn a_phrase_that_once_acted_on_the_conversation_goes_to_the_model() {
    for (phrase, lang) in [
        ("Merci.", Lang::Fr),
        ("Au revoir.", Lang::Fr),
        ("Nouvelle conversation.", Lang::Fr),
        ("Coupe ta voix.", Lang::Fr),
        ("Goodbye.", Lang::En),
        ("Mute your voice.", Lang::En),
    ] {
        let mut s = setup(
            vec![says(&["Un."]), says(&["D'accord."])],
            FakeTools::new(&[]),
            true,
        );
        let _listener = s.orchestrator.listen().unwrap();
        wake(&s.orchestrator, &mut s.events).await;
        spoken_turn(&mut s, "Compte.", Lang::Fr).await;
        let conversation = s.orchestrator.session_id();

        spoken_turn(&mut s, phrase, lang).await;

        assert_eq!(s.model.requests().len(), 2, "{phrase}");
        assert_eq!(s.orchestrator.session_id(), conversation, "{phrase}");
        assert_eq!(
            s.orchestrator.listen_state(),
            ListenState::Active,
            "{phrase}"
        );
        assert!(s.orchestrator.voice_output(), "{phrase}");
    }
}

/// A typed « oui » while a turn runs is a request like any other: it takes
/// the turn's place.
#[tokio::test]
async fn a_text_typed_over_a_running_turn_reaches_the_model() {
    let (orchestrator, mut events, _voice, _engine, cards, _bus) = driven();
    let first = orchestrator.submit(ask("Supprime a.txt")).await.unwrap();
    assert_eq!(next(&mut events).await.turn_id.as_ref(), Some(&first));

    let outcome = orchestrator
        .try_handle(Command::typed("Oui".to_owned()))
        .await;

    assert!(
        matches!(outcome, Ok(CommandOutcome::TurnStarted { .. })),
        "{outcome:?}"
    );
    until_ended(&mut events, &first).await;
    assert_eq!(cards.decided(), Vec::new());
}
