//! The direct commands said aloud, run by the orchestrator, with
//! the mock voice and a scripted or driven engine: « oui » and « non » answer
//! the running turn's card, a short phrase in the user's language confirms a
//! pause or a goodbye, and a phrase about the last answer, said or typed, goes
//! to the model.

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
    AlwaysOffer, ChatMessage, Command, CommandError, CommandOutcome, Event, EventEnvelope, Lang,
    ListenState, Notice, PermissionRequest, PlanId, PlannedCall, PluginId, ToolAsk, ToolCall,
    ToolCallId, ToolEffect, ToolPlan, TurnStatus, UserDecision, UserInput, VoiceEvent,
};
use support::{
    DrivenEngine, FakeCards, ask, done, eventually, next, said, setup, setup_engine_with_cards,
    spoken_turn, until, until_ended, wake,
};
use tokio::sync::broadcast;

/// The next notice.
async fn notice(events: &mut broadcast::Receiver<EventEnvelope>) -> Notice {
    let seen = until(events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    match seen.into_iter().last().unwrap().event {
        Event::Notice { notice } => notice,
        _ => unreachable!(),
    }
}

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
async fn a_pause_pauses_and_a_goodbye_is_confirmed_in_the_users_language() {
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

    wake(&s.orchestrator, &mut s.events).await;
    s.voice.emit(said("Goodbye.", Lang::En));
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert_eq!(notice(&mut s.events).await.text, "Goodbye.");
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
    // Handled before the turn's end: one listener, in order.
    voice.emit(said("Reparle.", Lang::Fr));
    notice(&mut events).await;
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

/// Types `text` in the HUD (`turn.submit`).
async fn typed(orchestrator: &Orchestrator, text: &str) -> CommandOutcome {
    orchestrator
        .try_handle(Command::typed(text.to_owned()))
        .await
        .unwrap()
}

#[tokio::test]
async fn a_typed_oui_or_non_answers_the_open_card_instead_of_starting_a_turn() {
    // The protocol's `turn.submit` answers an open card with « oui »
    // or « non » (reply `accepted`), as when said aloud.
    let (orchestrator, mut events, _voice, engine, cards, _bus) = driven();
    for (word, decision) in [
        ("oui", UserDecision::AllowOnce),
        ("Non.", UserDecision::Deny),
    ] {
        let CommandOutcome::TurnStarted { turn_id } = typed(&orchestrator, "Supprime a.txt").await
        else {
            panic!("no turn started");
        };
        // Its own start, read before the answer.
        assert_eq!(next(&mut events).await.turn_id.as_ref(), Some(&turn_id));
        cards.open(turn_id.clone());
        assert_eq!(typed(&orchestrator, word).await, CommandOutcome::Accepted);
        assert_eq!(cards.decided().last(), Some(&(turn_id.clone(), decision)));
        // The same turn goes on, and ends as the engine says.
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
async fn a_typed_oui_while_a_turn_runs_with_no_card_is_refused_and_the_turn_goes_on() {
    // The card answered by its button already: a « oui » typed after it
    // must not start a turn that would cut the approved calls.
    let (orchestrator, mut events, _voice, engine, cards, _bus) = driven();
    let CommandOutcome::TurnStarted { turn_id } = typed(&orchestrator, "Supprime a.txt").await
    else {
        panic!("no turn started");
    };
    assert_eq!(next(&mut events).await.turn_id.as_ref(), Some(&turn_id));
    let outcome = typed(&orchestrator, "Oui").await;
    assert!(
        matches!(&outcome, CommandOutcome::Rejected {
            error: CommandError::InvalidArgument { reason }
        } if reason == "Je ne t'avais rien demandé."),
        "{outcome:?}"
    );
    engine.send(done(TurnStatus::Done));
    let seen = until_ended(&mut events, &turn_id).await;
    assert!(
        seen.iter()
            .all(|envelope| !matches!(envelope.event, Event::TurnStarted { .. })),
        "{seen:?}"
    );
    assert!(
        matches!(
            seen.last().map(|envelope| &envelope.event),
            Some(Event::TurnEnded {
                status: TurnStatus::Done,
                ..
            })
        ),
        "{seen:?}"
    );
    assert_eq!(cards.decided(), Vec::new());
    assert_eq!(orchestrator.session().turns.len(), 1);
}

#[tokio::test]
async fn a_typed_oui_with_no_turn_running_is_a_request() {
    let (orchestrator, mut events, _voice, _engine, cards, _bus) = driven();
    assert!(matches!(
        typed(&orchestrator, "Oui").await,
        CommandOutcome::TurnStarted { .. }
    ));
    assert_eq!(
        next(&mut events).await.event,
        Event::TurnStarted {
            input: UserInput::Text {
                attachments: None,
                text: "Oui".into()
            },
            lang: Lang::Fr,
        }
    );
    assert_eq!(cards.decided(), Vec::new());
}
