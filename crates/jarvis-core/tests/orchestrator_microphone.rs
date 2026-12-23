//! The microphone's mode (`voice.set_mode`, ADR-0124): cut, opened again in
//! the mode it had, and push to talk, a setting. What the voice is told, what
//! the clients are, and what a closed microphone does to the listening.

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

use fakes::{Answer, FakeTools, says, text};
use jarvis_core::{EventBus, StatusBoard};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Event, Lang, ListenState, TurnStatus,
    VoiceEvent, VoiceMode,
};
use support::{FakeCards, Setup, ask, next, said, setup, spoken_turn, until_ended, wake};

async fn send(s: &Setup, command: Command) -> CommandOutcome {
    s.orchestrator.try_handle(command).await.unwrap()
}

async fn set_mode(s: &Setup, mode: VoiceMode) {
    assert_eq!(
        send(s, Command::VoiceSetMode { mode }).await,
        CommandOutcome::Accepted
    );
}

async fn key(s: &Setup, pressed: bool) -> CommandOutcome {
    send(s, Command::VoicePtt { pressed }).await
}

fn closed(mode: VoiceMode) -> CommandOutcome {
    CommandOutcome::Rejected {
        error: CommandError::MicrophoneClosed { mode },
    }
}

/// The events published so far.
fn published(s: &mut Setup) -> Vec<Event> {
    std::iter::from_fn(|| s.events.try_recv().ok())
        .map(|envelope| envelope.event)
        .collect()
}

/// The modes published so far.
fn modes(s: &mut Setup) -> Vec<VoiceMode> {
    published(s)
        .into_iter()
        .filter_map(|event| match event {
            Event::VoiceMode { mode } => Some(mode),
            _ => None,
        })
        .collect()
}

fn quiet() -> Setup {
    setup(vec![says(&["Un."])], FakeTools::new(&[]), true)
}

#[tokio::test]
async fn the_microphone_cut_then_opened_again_is_published_each_time() {
    let mut s = quiet();
    let board = StatusBoard::new(
        EventBus::new(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
        "0.1.0".to_owned(),
    );
    set_mode(&s, VoiceMode::Muted).await;
    assert_eq!(s.voice.mode(), VoiceMode::Muted);
    assert_eq!(board.status().voice_mode, VoiceMode::Muted);
    // Asked twice, said once.
    set_mode(&s, VoiceMode::Muted).await;
    assert_eq!(modes(&mut s), [VoiceMode::Muted]);
    // Cut for as long as Jarvis runs: nothing is recorded.
    assert_eq!(s.settings.settings(), None);

    set_mode(&s, VoiceMode::Listen).await;
    assert_eq!(s.voice.mode(), VoiceMode::Listen);
    assert_eq!(board.status().voice_mode, VoiceMode::Listen);
    assert_eq!(modes(&mut s), [VoiceMode::Listen]);
}

#[tokio::test]
async fn a_mode_the_voice_refuses_changes_nothing() {
    let mut s = quiet();
    s.voice.refuse_modes(true);
    for mode in [VoiceMode::Muted, VoiceMode::Ptt] {
        assert!(matches!(
            send(&s, Command::VoiceSetMode { mode }).await,
            CommandOutcome::Rejected {
                error: CommandError::VoiceUnavailable { .. }
            }
        ));
    }
    assert_eq!(s.orchestrator.voice_mode(), VoiceMode::Listen);
    assert!(!s.orchestrator.settings().push_to_talk);
    assert_eq!(published(&mut s), []);
}

#[tokio::test]
async fn push_to_talk_is_a_setting_that_a_cut_microphone_keeps() {
    let mut s = quiet();
    set_mode(&s, VoiceMode::Ptt).await;
    let recorded = s.settings.settings().unwrap();
    assert!(recorded.push_to_talk);
    assert!(published(&mut s).contains(&Event::SettingsChanged { settings: recorded }));

    set_mode(&s, VoiceMode::Muted).await;
    assert!(s.orchestrator.settings().push_to_talk);
    set_mode(&s, VoiceMode::Listen).await;
    assert!(!s.settings.settings().unwrap().push_to_talk);
}

#[tokio::test]
async fn the_settings_screen_changes_the_mode_but_never_opens_a_cut_microphone() {
    let mut s = quiet();
    let with = |s: &Setup, push_to_talk| Command::SettingsUpdate {
        settings: Box::new(CoreSettings {
            push_to_talk,
            ..s.orchestrator.settings()
        }),
    };
    assert_eq!(send(&s, with(&s, true)).await, CommandOutcome::Accepted);
    assert_eq!(s.voice.mode(), VoiceMode::Ptt);
    assert_eq!(modes(&mut s), [VoiceMode::Ptt]);

    set_mode(&s, VoiceMode::Muted).await;
    assert_eq!(send(&s, with(&s, false)).await, CommandOutcome::Accepted);
    assert_eq!(s.voice.mode(), VoiceMode::Muted);
    assert_eq!(modes(&mut s), [VoiceMode::Muted]);
}

#[tokio::test]
async fn at_start_the_recorded_mode_is_told_to_the_voice() {
    let mut config = support::config(true);
    config.settings.push_to_talk = true;
    let mut s = support::setup_config(
        Vec::new(),
        FakeTools::new(&[]),
        config,
        Arc::new(MockVoiceLink::default()),
    );
    s.orchestrator.follow_microphone().await;
    assert_eq!(s.voice.mode(), VoiceMode::Ptt);
    assert_eq!(modes(&mut s), [VoiceMode::Ptt]);
}

#[tokio::test]
async fn a_cut_microphone_refuses_the_key_and_the_wake() {
    let mut s = quiet();
    set_mode(&s, VoiceMode::Muted).await;
    published(&mut s);
    assert_eq!(key(&s, true).await, closed(VoiceMode::Muted));
    assert_eq!(
        send(&s, Command::ListenWake).await,
        closed(VoiceMode::Muted)
    );
    // The release of a key held as the microphone was cut never opens it.
    assert_eq!(key(&s, false).await, CommandOutcome::Accepted);
    assert_eq!(s.voice.mode(), VoiceMode::Muted);
    assert!(!s.voice.ptt_pressed());
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
    assert_eq!(published(&mut s), []);
}

#[tokio::test]
async fn in_push_to_talk_only_the_key_opens_the_listening() {
    let mut s = quiet();
    let _listener = s.orchestrator.listen().unwrap();
    set_mode(&s, VoiceMode::Ptt).await;
    published(&mut s);
    assert_eq!(send(&s, Command::ListenWake).await, closed(VoiceMode::Ptt));

    assert_eq!(key(&s, true).await, CommandOutcome::Accepted);
    assert!(s.voice.ptt_pressed());
    // A held key is no change of mode.
    assert_eq!(modes(&mut s), []);
    s.voice.emit(VoiceEvent::SpeechStart);
    assert_eq!(key(&s, false).await, CommandOutcome::Accepted);
    // The key let go leaves the mode the user chose, not `Listen`.
    assert_eq!(s.voice.mode(), VoiceMode::Ptt);
    spoken_turn(&mut s, "Quelle heure est-il ?", Lang::Fr).await;
    // No window follows the answer: nothing would be heard in it.
    support::eventually(|| s.orchestrator.listen_state() == ListenState::Idle).await;
    assert_eq!(modes(&mut s), []);
}

#[tokio::test]
async fn cutting_the_microphone_rests_the_listening_and_lets_the_turn_go_on() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    assert_eq!(key(&s, true).await, CommandOutcome::Accepted);
    let conversation = s.orchestrator.session().id;

    set_mode(&s, VoiceMode::Muted).await;
    assert!(!s.voice.ptt_pressed(), "the held key is let go");
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
    let session = s.orchestrator.session();
    assert_eq!(session.id, conversation);
    assert_eq!(session.turns[0].status, TurnStatus::Running);

    // A name heard just before the cut wakes nothing after it.
    s.voice.emit(VoiceEvent::Wake);
    s.voice.emit(said("Et le dîner ?", Lang::Fr));
    s.voice.emit(VoiceEvent::BargeIn);
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.orchestrator.listen_state(), ListenState::Idle);
    assert_eq!(s.orchestrator.session().turns.len(), 1);
}

#[tokio::test]
async fn quick_clicks_leave_the_last_mode_asked() {
    let mut s = quiet();
    let (a, b, c) = tokio::join!(
        send(
            &s,
            Command::VoiceSetMode {
                mode: VoiceMode::Muted
            }
        ),
        send(
            &s,
            Command::VoiceSetMode {
                mode: VoiceMode::Listen
            }
        ),
        send(
            &s,
            Command::VoiceSetMode {
                mode: VoiceMode::Muted
            }
        ),
    );
    assert_eq!([a, b, c], [(); 3].map(|()| CommandOutcome::Accepted));
    assert_eq!(s.voice.mode(), VoiceMode::Muted);
    assert_eq!(s.orchestrator.voice_mode(), VoiceMode::Muted);
    assert_eq!(
        modes(&mut s),
        [VoiceMode::Muted, VoiceMode::Listen, VoiceMode::Muted]
    );
}
