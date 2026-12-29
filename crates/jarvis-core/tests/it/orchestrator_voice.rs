//! The orchestrator and the voice: a spoken request starts a turn, « stop »
//! and a barge-in end it, the speech state and the first word heard
//! (ENF-01) come from `tts.started` / `tts.ended`, and nothing is spoken
//! once a turn is interrupted.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use fakes::{Answer, FakeTools, profile, says, text};
use jarvis_protocol::mock::MockModelServer;
use jarvis_protocol::{
    Event, Lang, ModelHealth, ModelServer, TurnStatus, UserInput, VoiceEvent, VoiceHealth,
};
use support::{NOW_MS, ask, next, said, setup, until, until_ended, wake};

fn is_ended(event: &Event, wanted: TurnStatus) -> bool {
    matches!(event, Event::TurnEnded { status, .. } if *status == wanted)
}

#[tokio::test]
async fn a_spoken_turn_is_ended_once_after_its_last_sentence() {
    let mut s = setup(
        vec![says(&["Bonjour. ", "Comment ça va ?"])],
        FakeTools::new(&[]),
        true,
    );
    let turn = s.orchestrator.submit(ask("salut")).await.unwrap();
    until_ended(&mut s.events, &turn).await;
    assert_eq!(s.voice.spoken().len(), 2);
    assert_eq!(s.voice.ended(), vec![turn]);
}

#[tokio::test]
async fn code_at_the_start_of_a_line_mutes_nothing_of_the_turn() {
    let mut s = setup(
        vec![says(&[
            "```ls``` liste les fichiers.\n",
            "Tape ```cd a. ",
            "``` puis valide.\nSuite.",
        ])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn = s.orchestrator.submit(ask("aide-moi")).await.unwrap();
    until_ended(&mut s.events, &turn).await;
    let heard = ["ls liste les fichiers.", "Tape cd a.", "Suite."];
    let spoken = |s: &support::Setup| -> Vec<String> {
        s.voice
            .spoken()
            .into_iter()
            .map(|(_, text, _)| text)
            .collect()
    };
    assert_eq!(spoken(&s), heard);

    // « répète » reads the answer's lines the same way.
    s.voice.emit(said("répète", Lang::Fr));
    support::eventually(|| s.voice.spoken().len() == 2 * heard.len()).await;
    assert_eq!(spoken(&s)[heard.len()..], heard);
}

#[tokio::test]
async fn a_turn_not_spoken_is_not_ended_on_the_voice() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), false);
    let turn = s.orchestrator.submit(ask("salut")).await.unwrap();
    until_ended(&mut s.events, &turn).await;
    assert_eq!(s.voice.spoken(), Vec::new());
    assert_eq!(s.voice.ended(), Vec::new());
}

#[tokio::test]
async fn a_spoken_request_starts_a_turn_in_its_language() {
    let mut s = setup(vec![says(&["Hello."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    s.voice.emit(said("hi", Lang::En));

    let started = next(&mut s.events).await;
    assert_eq!(
        started.event,
        Event::TurnStarted {
            input: UserInput::Voice {
                text: "hi".into(),
                lang: Lang::En
            },
            lang: Lang::En,
        }
    );
    until_ended(&mut s.events, started.turn_id.as_ref().unwrap()).await;
    assert_eq!(s.voice.spoken()[0].2, Lang::En);
}

#[tokio::test]
async fn a_spoken_request_starts_no_turn_while_the_model_is_not_ready() {
    let mut s = setup(vec![says(&["Il est midi."])], FakeTools::new(&[]), true);
    let server = MockModelServer::default();
    let _relay = s.orchestrator.relay_model_health(&server);
    next(&mut s.events).await; // model.health: stopped
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;

    s.voice.emit(said("quelle heure est-il", Lang::Fr));
    let seen = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::Notice { .. })
    })
    .await;
    assert!(
        !seen
            .iter()
            .any(|envelope| matches!(envelope.event, Event::TurnStarted { .. })),
        "{seen:?}"
    );
    let Event::Notice { notice } = &seen.last().unwrap().event else {
        unreachable!()
    };
    assert_eq!(notice.text, "Le modèle n'est pas encore prêt.");
    assert_eq!(s.model.requests(), Vec::new());
    assert_eq!(s.orchestrator.session().turns, Vec::new());

    server.start(&profile()).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(
            envelope.event,
            Event::ModelHealth {
                health: ModelHealth::Ready
            }
        )
    })
    .await;
    s.voice.emit(said("quelle heure est-il", Lang::Fr));
    let started = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;
    until_ended(
        &mut s.events,
        started.last().unwrap().turn_id.as_ref().unwrap(),
    )
    .await;
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test]
async fn listening_twice_is_refused() {
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    assert!(s.orchestrator.listen().is_some());
    assert!(s.orchestrator.listen().is_none());
}

/// Says `stop` while a turn thinks, its window open or closed by
/// « merci », and checks that the turn ends interrupted and that nothing
/// reaches the model.
async fn stop_while_thinking(stop: &str, window_open: bool) {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    if !window_open {
        // The voice's events are handled in order: the window is closed
        // when « stop » comes.
        s.voice.emit(said("Merci.", Lang::Fr));
    }

    s.voice.emit(said(stop, Lang::Fr));
    let ended = until_ended(&mut s.events, &turn_id).await;
    assert!(
        is_ended(&ended.last().unwrap().event, TurnStatus::Interrupted),
        "{stop}"
    );
    // No new turn: « stop » never reaches the model, and nothing is said.
    assert_eq!(s.model.requests().len(), 1, "{stop}");
    assert_eq!(s.orchestrator.session().turns.len(), 1, "{stop}");
    assert!(s.voice.spoken().is_empty(), "{stop}");
}

#[tokio::test]
async fn stop_ends_the_turn_without_asking_the_model() {
    for stop in [
        "Jarvis, stop !",
        "Stop.",
        "stop",
        "Stop, stop.",
        "Stop ! Stop !",
        "Stoppe !",
        "Stop, arrête.",
        "Arrete.",
        "Stop toi.",
        "Arrête-toi !",
        "Arrêtez.",
        "Tais-toi.",
        "Chut !",
        "Ça suffit.",
        "Stop it!",
        "Shut up!",
        "Be quiet.",
    ] {
        stop_while_thinking(stop, true).await;
    }
}

#[tokio::test]
async fn stop_ends_a_turn_that_thinks_past_the_window() {
    for stop in ["Stop.", "Stop, stop !"] {
        stop_while_thinking(stop, false).await;
    }
}

#[tokio::test]
async fn a_barge_in_ends_the_turn() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Il fait"]))],
        FakeTools::new(&[]),
        true,
    );
    // At rest: a barge-in counts in every state (EF-05).
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = s.orchestrator.submit(ask("météo")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}

    s.voice.emit(VoiceEvent::BargeIn);
    let ended = until_ended(&mut s.events, &turn_id).await;
    assert!(is_ended(
        &ended.last().unwrap().event,
        TurnStatus::Interrupted
    ));
    assert!(s.voice.stops() >= 1);
}

#[tokio::test]
async fn a_barge_in_with_no_turn_still_stops_the_voice() {
    // The end of an answer may still be playing after its turn.
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    s.voice.emit(VoiceEvent::BargeIn);
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while s.voice.stops() == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the voice was not stopped");
}

#[tokio::test]
async fn the_listener_never_keeps_the_orchestrator_alive() {
    let s = setup(Vec::new(), FakeTools::new(&[]), true);
    let listener = s.orchestrator.listen().unwrap();
    drop(s.orchestrator);
    // Its next event finds the orchestrator gone, and it ends.
    s.voice.emit(VoiceEvent::BargeIn);
    tokio::time::timeout(std::time::Duration::from_secs(5), listener)
        .await
        .expect("the listener outlived the orchestrator")
        .unwrap();
    assert_eq!(s.voice.stops(), 0);
}

#[tokio::test]
async fn speech_state_and_first_word_come_from_the_voice() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Bonjour. Ensuite"]))],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    // The user stopped speaking one second before the clock's time.
    s.voice.emit(VoiceEvent::Final {
        text: "salut".into(),
        lang: Lang::Fr,
        speech_start_ms: Some(jarvis_protocol::Timestamp::new(NOW_MS - 1_000)),
        speech_end_ms: jarvis_protocol::Timestamp::new(NOW_MS - 1_000),
    });
    let started = next(&mut s.events).await;
    let turn_id = started.turn_id.unwrap();

    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    let speaking = until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::SpeechState { .. })
    })
    .await;
    let speaking = speaking.last().unwrap();
    assert_eq!(speaking.event, Event::SpeechState { speaking: true });
    assert_eq!(speaking.turn_id.as_ref(), Some(&turn_id));

    s.orchestrator.interrupt(&turn_id).await.unwrap();
    let ended = until_ended(&mut s.events, &turn_id).await;
    let Event::TurnEnded { latency, .. } = &ended.last().unwrap().event else {
        panic!("{ended:?}");
    };
    // Measured from the end of speech (ENF-01), not from the turn's start:
    // the clock is stopped, so exactly the second before it.
    assert_eq!(
        latency.first_word_ms,
        Some(jarvis_protocol::Millis::new(1_000))
    );

    s.voice.emit(VoiceEvent::TtsEnded {
        turn_id: turn_id.clone(),
    });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::SpeechState { speaking: false }
    );
}

#[tokio::test]
async fn a_first_word_heard_after_the_end_is_kept_in_the_session() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(
        s.orchestrator.session().turns[0]
            .latency
            .unwrap()
            .first_word_ms,
        None
    );

    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    next(&mut s.events).await;
    let latency = s.orchestrator.session().turns[0].latency.unwrap();
    assert!(latency.first_word_ms.is_some());
}

#[tokio::test]
async fn voice_health_is_published() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    s.voice.emit(VoiceEvent::Health {
        health: VoiceHealth::NoDevice,
    });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceHealth {
            health: VoiceHealth::NoDevice
        }
    );
}
