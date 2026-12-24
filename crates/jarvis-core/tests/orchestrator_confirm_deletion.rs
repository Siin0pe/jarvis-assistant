//! « Vas-y supprime », said while the running turn waits on a card
//! (ADR-0130): it accepts one that only deletes, never another, and is a
//! request with none open.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;

use jarvis_core::{EventBus, SessionManager};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{Event, EventEnvelope, Lang, TurnId, UserDecision, UserInput};
use support::{
    DrivenEngine, FakeCards, eventually, next, said, setup_engine_with_cards, until, wake,
};
use tokio::sync::broadcast::Receiver;

/// What the running turn waits on.
#[derive(Clone, Copy, PartialEq)]
enum Waits {
    Deletion,
    AnotherStep,
    NoCard,
}

/// Says `words` while a turn runs; the cards, the turn, and the events
/// since.
async fn answered(words: &str, on: Waits) -> (Arc<FakeCards>, TurnId, Receiver<EventEnvelope>) {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let cards = Arc::new(FakeCards::default());
    let orchestrator = setup_engine_with_cards(
        Arc::new(DrivenEngine::default()),
        voice.clone(),
        bus,
        false,
        Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
        cards.clone(),
    );
    let listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    voice.emit(said("Occupe-toi de Vacances.", Lang::Fr));
    let turn_id = next(&mut events).await.turn_id.unwrap();
    if on != Waits::NoCard {
        cards.open(turn_id.clone());
    }
    *cards.another_step.lock() = on == Waits::AnotherStep;
    voice.emit(said(words, Lang::Fr));
    if on == Waits::Deletion {
        eventually(|| !cards.decided().is_empty()).await;
    } else {
        until(&mut events, |envelope| {
            matches!(
                &envelope.event,
                Event::TurnStarted { input: UserInput::Voice { text, .. } } if text == words
            )
        })
        .await;
    }
    drop(listener);
    (cards, turn_id, events)
}

#[tokio::test]
async fn words_that_say_to_delete_accept_a_deletion() {
    for words in [
        "Ouais, vas-y, supprime !",
        "Supprime-le.",
        "Euh, oui, supprime-le.",
    ] {
        let (cards, turn_id, _events) = answered(words, Waits::Deletion).await;
        assert_eq!(cards.decided(), [(turn_id, UserDecision::AllowOnce)]);
    }
}

#[tokio::test]
async fn words_that_say_to_delete_never_accept_another_step() {
    // The model reads them, as any other request.
    let (cards, _, _events) = answered("Vas-y, supprime-le.", Waits::AnotherStep).await;
    assert_eq!(cards.decided(), []);
}

#[tokio::test]
async fn words_that_say_to_delete_are_a_request_with_no_card_open() {
    // « J'ai trouvé brouillon.txt. » « Supprime-le. »
    let (cards, _, _events) = answered("Supprime-le.", Waits::NoCard).await;
    assert_eq!(cards.decided(), []);
}
