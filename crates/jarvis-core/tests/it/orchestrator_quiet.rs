//! Pausing and stopping through the model, and « tu es là ? », with the
//! mock voice and the scripted model: « pause » said with more words goes to
//! the model, whose `listen.pause` pauses listening as the short intent
//! request's `pause` does, the conversation kept; « arrête de parler » worded freely makes it
//! call `turn.stop`, which cuts the voice and ends the turn interrupted;
//! « Jarvis, es-tu là ? » is answered « Oui, je suis là. » without the model.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use fakes::{FakeTools, calls, says};
use jarvis_protocol::{
    Event, EventEnvelope, Lang, ListenState, Notice, TurnStatus, UserInput, VoiceEvent,
};
use support::{said, setup, spoken_turn, until, until_ended, wake};
use tokio::sync::broadcast;

/// The next notice.
async fn notice(events: &mut broadcast::Receiver<EventEnvelope>) -> Notice {
    let seen = until(events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    match seen.into_iter().last().unwrap().event {
        Event::Notice { notice } => notice,
        other => panic!("not a notice: {other:?}"),
    }
}

#[tokio::test]
async fn pause_said_with_more_words_pauses_through_the_model_and_keeps_the_conversation() {
    let mut s = setup(
        vec![calls(&[("listen.pause", "{}")]), says(&["Il est midi."])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let conversation = s.orchestrator.session().id;

    let turn_id = spoken_turn(&mut s, "Pause, s'il te plaît, Jarvis.", Lang::Fr).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    assert_eq!(s.voice.listen_state(), ListenState::Paused);
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.output, "Je me mets en pause.");
    assert_eq!(turn.status, TurnStatus::Done);
    assert!(
        s.voice
            .spoken()
            .iter()
            .any(|(id, text, _)| *id == turn_id && text == "Je me mets en pause.")
    );

    // What is said during the pause opens no turn; « Jarvis » takes the
    // same conversation up again: the next turn is the request said after
    // it. The voice's events are read in order.
    s.voice.emit(VoiceEvent::TtsEnded { turn_id });
    s.voice.emit(VoiceEvent::SpeechStart);
    s.voice.emit(said("Va voir si tu réponds.", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await
    .pop()
    .unwrap();
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: "Quelle heure est-il ?".into(),
                lang: Lang::Fr
            },
            lang: Lang::Fr,
        }
    );
    until_ended(&mut s.events, &started.turn_id.unwrap()).await;
    assert_eq!(s.model.requests().len(), 2);
    assert_eq!(s.orchestrator.session().id, conversation);
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}

#[tokio::test]
async fn stop_talking_worded_freely_cuts_the_voice_and_ends_the_turn_interrupted() {
    let mut s = setup(
        vec![calls(&[("turn.stop", "{}")])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let stops = s.voice.stops();

    spoken_turn(&mut s, "Arrête de parler, s'il te plaît.", Lang::Fr).await;
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.status, TurnStatus::Interrupted);
    assert_eq!(turn.output, "");
    assert!(s.voice.stops() > stops, "the voice is cut");
    assert_eq!(s.model.requests().len(), 1, "the model is not asked again");
    // As after « stop »: listening goes on.
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
}

#[tokio::test]
async fn are_you_there_is_answered_without_the_model() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    s.voice.emit(said("Jarvis, es-tu là ?", Lang::Fr));
    let here = notice(&mut s.events).await;
    assert_eq!(here.text, "Oui, je suis là.");
    assert!(here.spoken);
    assert_eq!(s.model.requests().len(), 0);
    assert_eq!(s.orchestrator.session().turns.len(), 0);
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);

    s.voice.emit(said("Are you there?", Lang::En));
    assert_eq!(notice(&mut s.events).await.text, "Yes, I'm here.");
}
