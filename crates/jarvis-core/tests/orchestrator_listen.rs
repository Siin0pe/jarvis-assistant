//! The listening states through the orchestrator (EF-25 to EF-27):
//! the wake word and the shortcut wake Jarvis, other voices are ignored out
//! of a conversation that listens, « pause » keeps the conversation for the
//! next wake, « au revoir » and `listen.stop` close it.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::{
    Command, CommandOutcome, Event, Lang, ListenState, TurnStatus, VoiceEvent, VoiceMode,
    WakeSource,
};
use support::{Setup, ask, next, said, setup, spoken_turn, until_ended, wake};

/// The events a push-to-talk press publishes: `listen.state` ACTIVE, then
/// the wake that acknowledges the key.
async fn woke_by_the_key(s: &mut Setup) {
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenState {
            state: ListenState::Active
        }
    );
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ListenWoke {
            source: WakeSource::Shortcut
        }
    );
}

/// The next event but notices is `listen.state` with `state`, and the voice
/// was told. The phrase confirming a pause or a goodbye is
/// `orchestrator_direct.rs`'s.
async fn now(s: &mut Setup, state: ListenState) {
    let mut event = next(&mut s.events).await.event;
    while matches!(event, Event::Notice { .. } | Event::SessionChanged { .. }) {
        event = next(&mut s.events).await.event;
    }
    assert_eq!(event, Event::ListenState { state });
    if state == ListenState::Active {
        // Every state is ACTIVE here after a wake: `listen.woke` follows it.
        assert!(matches!(
            next(&mut s.events).await.event,
            Event::ListenWoke { .. }
        ));
    }
    assert_eq!(s.voice.listen_state(), state);
    assert_eq!(s.orchestrator.listen_state(), state);
}

#[tokio::test]
async fn at_rest_only_the_wake_word_counts() {
    let mut s = setup(vec![says(&["Il est 9 h 30."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);

    // Someone talks in the room: no turn (EF-25). The wake that follows is
    // handled after it, so its state is the next event.
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    now(&mut s, ListenState::Active).await;
    assert_eq!(s.model.requests().len(), 0);
    assert_eq!(s.orchestrator.session().turns.len(), 0);

    spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
    assert_eq!(s.model.requests().len(), 1);
}

#[tokio::test]
async fn jarvis_pause_then_jarvis_finds_the_same_conversation() {
    // A pause keeps the conversation: « Jarvis » resumes the same one.
    let mut s = setup(
        vec![says(&["Un."]), says(&["Deux."])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    s.voice.emit(VoiceEvent::Wake);
    now(&mut s, ListenState::Active).await;
    spoken_turn(&mut s, "Compte avec moi.", Lang::Fr).await;
    let conversation = s.orchestrator.session().id;

    s.voice.emit(said("Jarvis, pause.", Lang::Fr));
    now(&mut s, ListenState::Paused).await;
    // Paused: another voice is not a request; the wake word resumes.
    s.voice.emit(said("Et le dîner ?", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    now(&mut s, ListenState::Active).await;
    spoken_turn(&mut s, "Continue.", Lang::Fr).await;

    let session = s.orchestrator.session();
    assert_eq!(session.id, conversation);
    assert_eq!(session.turns.len(), 2);
    // « pause » never reached the model, and the model read the turn before.
    assert_eq!(s.model.requests().len(), 2);
    let request = s.model.requests().pop().unwrap();
    assert!(
        request.messages.iter().any(|m| fakes::text_of(m) == "Un."),
        "{:?}",
        request.messages
    );
}

#[tokio::test]
async fn goodbye_closes_the_conversation_and_the_next_wake_opens_a_new_one() {
    let mut s = setup(
        vec![says(&["Un."]), says(&["Deux."])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    s.voice.emit(VoiceEvent::Wake);
    now(&mut s, ListenState::Active).await;
    spoken_turn(&mut s, "Compte avec moi.", Lang::Fr).await;
    let closed = s.orchestrator.session().id;

    s.voice.emit(said("Au revoir, Jarvis !", Lang::Fr));
    now(&mut s, ListenState::Idle).await;
    s.voice.emit(VoiceEvent::Wake);
    now(&mut s, ListenState::Active).await;
    spoken_turn(&mut s, "Continue.", Lang::Fr).await;

    let session = s.orchestrator.session();
    assert_ne!(session.id, closed);
    assert_eq!(session.turns.len(), 1);
    let request = s.model.requests().pop().unwrap();
    assert!(
        !request.messages.iter().any(|m| fakes::text_of(m) == "Un."),
        "{:?}",
        request.messages
    );
}

#[tokio::test]
async fn the_commands_publish_each_new_state() {
    let mut s = setup(vec![says(&["Un."])], FakeTools::new(&[]), false);
    let turn_id = s.orchestrator.submit(ask("a")).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    let typed = s.orchestrator.session().id;

    for (command, state) in [
        (Command::ListenWake, ListenState::Active),
        (Command::ListenPause, ListenState::Paused),
        (Command::ListenWake, ListenState::Active),
    ] {
        assert_eq!(
            s.orchestrator.try_handle(command).await,
            Ok(CommandOutcome::Accepted)
        );
        now(&mut s, state).await;
    }
    // Neither the wake nor the pause touched the conversation.
    assert_eq!(s.orchestrator.session().id, typed);

    s.orchestrator
        .try_handle(Command::ListenStop)
        .await
        .unwrap();
    now(&mut s, ListenState::Idle).await;
    assert_eq!(
        next(&mut s.events).await.event,
        Event::SessionChanged {
            exchanges: Vec::new()
        }
    );
    assert_ne!(s.orchestrator.session().id, typed);

    // Nothing to pause at rest, nothing published.
    s.orchestrator
        .try_handle(Command::ListenPause)
        .await
        .unwrap();
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
    assert!(s.events.try_recv().is_err());
}

#[tokio::test]
async fn suspending_ends_the_turn_and_pauses_listening_in_the_same_conversation() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    // At rest, nothing to pause.
    s.orchestrator
        .try_handle(Command::ConversationSuspend)
        .await
        .unwrap();
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);

    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    let session = s.orchestrator.session().id;

    assert_eq!(
        s.orchestrator
            .try_handle(Command::ConversationSuspend)
            .await,
        Ok(CommandOutcome::Accepted)
    );

    let ended = until_ended(&mut s.events, &turn_id).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    assert_eq!(s.orchestrator.listen_state(), ListenState::Paused);
    assert_eq!(s.orchestrator.session().id, session);
}

#[tokio::test]
async fn in_a_pause_a_transcript_never_cuts_the_answer_a_barge_in_does() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    s.orchestrator
        .try_handle(Command::ListenPause)
        .await
        .unwrap();
    now(&mut s, ListenState::Paused).await;

    // « stop » transcribed in a pause is another voice (EF-25).
    s.voice.emit(said("stop", Lang::Fr));
    s.voice.emit(VoiceEvent::Wake);
    now(&mut s, ListenState::Active).await;
    assert_eq!(s.voice.stops(), 0);
    assert_eq!(
        s.orchestrator.session().turns[0].status,
        TurnStatus::Running
    );

    // Speaking over the answer cuts it, paused or not (EF-05).
    s.orchestrator
        .try_handle(Command::ListenPause)
        .await
        .unwrap();
    now(&mut s, ListenState::Paused).await;
    s.voice.emit(VoiceEvent::BargeIn);
    let ended = until_ended(&mut s.events, &turn_id).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
}

/// Holding Space opens listening without the wake word, and
/// releasing it makes the end of the speech the end of the request.
#[tokio::test]
async fn push_to_talk_opens_a_turn_without_the_wake_word() {
    let mut s = setup(vec![says(&["Il est 9 h 30."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);

    // The key goes down: the microphone is in `Ptt` mode, and the
    // conversation opens as a shortcut does, without « Jarvis ».
    assert_eq!(
        s.orchestrator
            .try_handle(Command::VoicePtt { pressed: true })
            .await,
        Ok(CommandOutcome::Accepted)
    );
    assert_eq!(s.voice.mode(), VoiceMode::Ptt);
    assert!(s.voice.ptt_pressed());
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    woke_by_the_key(&mut s).await;

    // The user speaks and lets the key go: the voice ends the utterance
    // where the audio stops, and sends its final.
    s.voice.emit(VoiceEvent::SpeechStart);
    assert_eq!(
        s.orchestrator
            .try_handle(Command::VoicePtt { pressed: false })
            .await,
        Ok(CommandOutcome::Accepted)
    );
    assert!(!s.voice.ptt_pressed());
    assert_eq!(s.voice.mode(), VoiceMode::Listen);

    spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
    assert_eq!(s.model.requests().len(), 1);
    // No `voice.wake` was emitted: the request was heard because of the
    // key, not the wake word.
    assert_eq!(s.orchestrator.session().turns.len(), 1);
}

/// A key pressed and released with nothing said opens no turn.
#[tokio::test]
async fn a_released_key_without_speech_opens_nothing() {
    let mut s = setup(vec![says(&["Inutile."])], FakeTools::new(&[]), true);
    let _listener = s.orchestrator.listen().unwrap();

    for pressed in [true, false] {
        assert_eq!(
            s.orchestrator
                .try_handle(Command::VoicePtt { pressed })
                .await,
            Ok(CommandOutcome::Accepted)
        );
    }
    woke_by_the_key(&mut s).await;

    // No final came: nothing was said, so no turn starts and the model is
    // never asked.
    tokio::task::yield_now().await;
    assert_eq!(s.model.requests().len(), 0);
    assert_eq!(s.orchestrator.session().turns.len(), 0);
    assert!(!s.voice.ptt_pressed());
}
