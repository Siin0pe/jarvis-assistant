//! An interruption while the voice is busy: handing a sentence over, or in
//! the middle of a listening transition. Nothing more is spoken, the voice
//! falls silent at once, and « Arrêter » stops hearing requests first. A
//! conversation's end that comes meanwhile spares the request made before it.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::time;

use std::sync::Arc;

use fakes::{Answer, FakeTools, says, text};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    AudioDevice, Command, CoreSettings, Event, Lang, ListenState, TurnStatus, VoiceError,
    VoiceEvent, VoiceLevels, VoiceLink, VoiceMode,
};
use support::{ask, said, setup_with, until_ended};
use time::after;
use tokio::sync::{mpsc, watch};

/// A voice that holds each `speak` until the test opens it, to stop a turn
/// while it is handing its sentences over, and each `set_listen_state` while
/// the test asks, to interrupt Jarvis in the middle of a transition.
#[derive(Default)]
struct HeldVoice {
    inner: MockVoiceLink,
    open: watch::Sender<bool>,
    transition_held: watch::Sender<bool>,
    /// Holds `stop` and `stop_turn`, once the mock has taken them.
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
        let mut held = self.stop_held.subscribe();
        held.wait_for(|held| !*held).await.expect("voice dropped");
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

/// The five minutes end while a request typed before them still waits for the
/// turn lock: it goes on in its conversation.
#[tokio::test(start_paused = true)]
async fn a_request_submitted_at_the_session_end_is_not_interrupted() {
    let answers = vec![says(&["Un."]), Answer::Hang(text(&["Deux"]))];
    let voice = Arc::new(HeldVoice::default());
    let mut s = setup_with(answers, FakeTools::new(&[]), false, voice);
    let _listener = s.orchestrator.listen().unwrap();
    let first = s.orchestrator.submit(ask("premier")).await.unwrap();
    until_ended(&mut s.events, &first).await;
    let conversation = s.orchestrator.session_id();
    s.voice.stop_held.send_replace(true);

    let due = async {
        after(300_001).await;
        s.voice.stop_held.send_replace(false);
    };
    // In this order: the interruption holds the turn lock, the request queues
    // for it, then the five minutes end.
    let (interrupted, second, ()) = tokio::join!(
        biased;
        s.orchestrator.interrupt(&first),
        s.orchestrator.submit(ask("deuxième")),
        due,
    );
    interrupted.unwrap();
    let second = second.unwrap();
    after(1).await;

    assert_eq!(s.orchestrator.active_turn(), Some(second));
    assert_eq!(s.orchestrator.session_id(), conversation);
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
