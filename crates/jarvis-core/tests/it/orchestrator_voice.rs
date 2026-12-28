//! The orchestrator and the voice: a spoken request starts a turn, « stop »
//! and a barge-in end it, the speech state and the first word heard
//! (ENF-01) come from `tts.started` / `tts.ended`, and nothing is spoken
//! once a turn is interrupted.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::sync::Arc;

use fakes::{Answer, FakeTools, profile, says, text};
use jarvis_protocol::mock::{MockModelServer, MockVoiceLink};
use jarvis_protocol::{
    AudioDevice, Command, CoreSettings, Event, Lang, ListenState, ModelHealth, ModelServer,
    TurnStatus, UserInput, VoiceError, VoiceEvent, VoiceHealth, VoiceLevels, VoiceLink, VoiceMode,
};
use support::{NOW_MS, ask, next, said, setup, setup_with, until, until_ended, wake};
use tokio::sync::{mpsc, watch};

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
            }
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

/// A voice that holds each `speak` until the test opens it, to stop a turn
/// while it is handing its sentences over, and each `set_listen_state` while
/// the test asks, to interrupt Jarvis in the middle of a transition.
#[derive(Default)]
struct HeldVoice {
    inner: MockVoiceLink,
    open: watch::Sender<bool>,
    transition_held: watch::Sender<bool>,
    /// Holds `stop_turn`, once the mock has taken it.
    stop_held: watch::Sender<bool>,
}

#[async_trait::async_trait]
impl VoiceLink for HeldVoice {
    async fn speak(
        &self,
        text: String,
        turn_id: jarvis_protocol::TurnId,
        lang: Lang,
    ) -> Result<(), VoiceError> {
        self.inner.speak(text, turn_id, lang).await?;
        let mut open = self.open.subscribe();
        open.wait_for(|open| *open).await.expect("voice dropped");
        Ok(())
    }
    async fn end_turn(&self, turn_id: jarvis_protocol::TurnId) {
        self.inner.end_turn(turn_id).await;
    }
    async fn stop(&self) {
        self.inner.stop().await;
    }
    async fn stop_turn(&self, turn_id: jarvis_protocol::TurnId) {
        self.inner.stop_turn(turn_id).await;
        let mut held = self.stop_held.subscribe();
        held.wait_for(|held| !*held).await.expect("voice dropped");
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        self.inner.set_mode(mode).await
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.inner.set_listen_state(state).await;
        let mut held = self.transition_held.subscribe();
        held.wait_for(|held| !*held).await.expect("voice dropped");
    }
    async fn push_to_talk(&self, pressed: bool, press: u32) {
        self.inner.push_to_talk(pressed, press).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.inner.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.inner.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceError> {
        self.inner.voices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.inner.report_levels(enabled).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.inner.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.inner.take_events()
    }
}

#[tokio::test]
async fn no_sentence_is_spoken_after_the_interruption() {
    // Two sentences arrive in one delta; « stop » comes while the first one
    // is handed to the voice.
    let mut s = setup_with(
        vec![Answer::Hang(text(&[
            "Première phrase du résumé. Deuxième phrase du résumé. Et",
        ]))],
        FakeTools::new(&[]),
        true,
        Arc::new(HeldVoice::default()),
    );
    let turn_id = s.orchestrator.submit(ask("résume")).await.unwrap();
    while s.voice.inner.spoken().is_empty() {
        tokio::task::yield_now().await;
    }

    let open_after_stop = async {
        while s.voice.inner.stops() == 0 {
            tokio::task::yield_now().await;
        }
        s.voice.open.send_replace(true);
    };
    let (interrupted, ()) = tokio::join!(s.orchestrator.interrupt(&turn_id), open_after_stop);
    interrupted.unwrap();
    until_ended(&mut s.events, &turn_id).await;

    let spoken: Vec<String> = s
        .voice
        .inner
        .spoken()
        .into_iter()
        .map(|(_, text, _)| text)
        .collect();
    assert_eq!(spoken, ["Première phrase du résumé."]);
}

#[tokio::test]
async fn an_interruption_silences_the_voice_before_a_listening_transition_ends() {
    for suspend in [false, true] {
        let voice = Arc::new(HeldVoice::default());
        let s = setup_with(Vec::new(), FakeTools::new(&[]), true, voice);
        let _listener = s.orchestrator.listen().unwrap();
        s.voice.transition_held.send_replace(true);

        let interrupt = async {
            // The wake is applied but not over: the listening is still changing.
            while s.voice.inner.listen_state() != ListenState::Active {
                tokio::task::yield_now().await;
            }
            if suspend {
                let suspend = Command::ConversationSuspend;
                s.orchestrator.try_handle(suspend).await.unwrap();
            } else {
                s.voice.inner.emit(VoiceEvent::BargeIn);
            }
        };
        let silenced = async {
            let silenced = within_5_s(|| s.voice.inner.stops() > 0).await;
            s.voice.transition_held.send_replace(false);
            assert!(silenced, "the voice waited, suspend: {suspend}");
        };
        let wake = s.orchestrator.try_handle(Command::ListenWake);
        tokio::join!(wake, interrupt, silenced).0.unwrap();
    }
}

#[tokio::test]
async fn suspending_stops_hearing_requests_before_the_turn_ends() {
    let answers = vec![
        Answer::Hang(text(&["Première phrase du résumé. Et"])),
        says(&["Il est midi."]),
    ];
    let voice = Arc::new(HeldVoice::default());
    let mut s = setup_with(answers, FakeTools::new(&[]), true, voice);
    let _listener = s.orchestrator.listen().unwrap();
    s.voice.inner.emit(VoiceEvent::Wake);
    assert!(within_5_s(|| s.orchestrator.listen_state() == ListenState::Active).await);
    let turn_id = s.orchestrator.submit(ask("résume")).await.unwrap();
    assert!(within_5_s(|| !s.voice.inner.spoken().is_empty()).await);

    let said_meanwhile = async {
        // The turn cannot end yet: its sentence is still being handed over.
        let paused = within_5_s(|| s.orchestrator.listen_state() == ListenState::Paused).await;
        s.voice.inner.emit(said("Quelle heure est-il ?", Lang::Fr));
        // Heard after the request, so the request was read once Active.
        s.voice.inner.emit(VoiceEvent::Wake);
        let read = within_5_s(|| s.orchestrator.listen_state() == ListenState::Active).await;
        s.voice.open.send_replace(true);
        paused && read
    };
    let suspend = s.orchestrator.try_handle(Command::ConversationSuspend);
    let (suspended, paused_first) = tokio::join!(suspend, said_meanwhile);
    suspended.unwrap();
    assert!(paused_first, "listening went on until the turn ended");
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.orchestrator.session().turns.len(), 1);
}

/// Whether `done` holds within 5 s.
async fn within_5_s(done: impl Fn() -> bool) -> bool {
    let wait = async {
        while !done() {
            tokio::task::yield_now().await;
        }
    };
    let limit = std::time::Duration::from_secs(5);
    tokio::time::timeout(limit, wait).await.is_ok()
}

/// The relay may end the turn `done` while the interruption still silences
/// the voice: it ends once, before the next turn starts, and the voice is
/// told that it has no more sentences.
#[tokio::test]
async fn a_turn_ending_done_while_interrupted_ends_once_before_the_next() {
    let voice = Arc::new(HeldVoice::default());
    let answers = vec![says(&["Bonjour"]), says(&["Suite"])];
    let mut s = setup_with(answers, FakeTools::new(&[]), true, voice);
    s.voice.stop_held.send_replace(true);
    let first = s.orchestrator.submit(ask("premier")).await.unwrap();
    // The relay has read the answer's end, and hands over its last words.
    assert!(within_5_s(|| !s.voice.inner.spoken().is_empty()).await);

    let ending = async {
        assert!(within_5_s(|| s.voice.inner.stops() > 0).await);
        s.voice.open.send_replace(true);
        // Told while the interruption still waits, by the relay alone.
        assert!(within_5_s(|| s.voice.inner.ended() == [first.clone()]).await);
        s.voice.stop_held.send_replace(false);
    };
    let (second, ()) = tokio::join!(s.orchestrator.submit(ask("deuxième")), ending);
    let second = second.unwrap();

    let seen = until_ended(&mut s.events, &second).await;
    let order: Vec<(bool, &Event)> = seen
        .iter()
        .filter(|envelope| {
            matches!(
                envelope.event,
                Event::TurnStarted { .. } | Event::TurnEnded { .. }
            )
        })
        .map(|envelope| (envelope.turn_id.as_ref() == Some(&first), &envelope.event))
        .collect();
    assert!(
        matches!(
            order.as_slice(),
            [
                (true, Event::TurnStarted { .. }),
                (
                    true,
                    Event::TurnEnded {
                        status: TurnStatus::Done,
                        ..
                    }
                ),
                (false, Event::TurnStarted { .. }),
                (false, Event::TurnEnded { .. }),
            ]
        ),
        "{order:?}"
    );
}
