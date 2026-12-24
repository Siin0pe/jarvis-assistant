//! The microphone's mode (`voice.mute`, `pushToTalk`, ADR-0124): cut, opened again in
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

async fn mute(s: &Setup, muted: bool) {
    assert_eq!(
        send(s, Command::VoiceMute { muted }).await,
        CommandOutcome::Accepted
    );
}

/// `pushToTalk` changed from the settings screen.
async fn push_to_talk(s: &Setup, push_to_talk: bool) -> CommandOutcome {
    let settings = Box::new(CoreSettings {
        push_to_talk,
        ..s.orchestrator.settings()
    });
    send(s, Command::SettingsUpdate { settings }).await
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
    mute(&s, true).await;
    assert_eq!(s.voice.mode(), VoiceMode::Muted);
    assert_eq!(board.status().voice_mode, VoiceMode::Muted);
    // Asked twice, said once.
    mute(&s, true).await;
    assert_eq!(modes(&mut s), [VoiceMode::Muted]);
    // Cut for as long as Jarvis runs: nothing is recorded.
    assert_eq!(s.settings.settings(), None);

    mute(&s, false).await;
    assert_eq!(s.voice.mode(), VoiceMode::Listen);
    assert_eq!(board.status().voice_mode, VoiceMode::Listen);
    assert_eq!(modes(&mut s), [VoiceMode::Listen]);
}

#[tokio::test]
async fn a_mode_the_voice_refuses_changes_nothing() {
    let mut s = quiet();
    s.voice.refuse_modes(true);
    for outcome in [
        send(&s, Command::VoiceMute { muted: true }).await,
        push_to_talk(&s, true).await,
    ] {
        assert!(matches!(
            outcome,
            CommandOutcome::Rejected {
                error: CommandError::VoiceUnavailable { .. }
            }
        ));
    }
    assert_eq!(s.orchestrator.voice_mode(), VoiceMode::Listen);
    assert!(!s.orchestrator.settings().push_to_talk);
    assert_eq!(s.settings.settings(), None);
    assert_eq!(published(&mut s), []);
}

#[tokio::test]
async fn opening_a_cut_microphone_finds_push_to_talk_and_never_writes_it() {
    let mut s = quiet();
    assert_eq!(push_to_talk(&s, true).await, CommandOutcome::Accepted);
    assert_eq!(s.voice.mode(), VoiceMode::Ptt);
    let recorded = s.settings.settings().unwrap();
    assert!(recorded.push_to_talk);
    assert_eq!(modes(&mut s), [VoiceMode::Ptt]);

    mute(&s, true).await;
    mute(&s, false).await;
    assert_eq!(s.voice.mode(), VoiceMode::Ptt);
    assert_eq!(modes(&mut s), [VoiceMode::Muted, VoiceMode::Ptt]);
    assert_eq!(s.orchestrator.settings(), recorded);
}

#[tokio::test]
async fn the_settings_screen_never_opens_a_cut_microphone() {
    let mut s = quiet();
    mute(&s, true).await;
    assert_eq!(push_to_talk(&s, true).await, CommandOutcome::Accepted);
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
    mute(&s, true).await;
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

/// A shortcut or the tray shows no refusal: a notice says why nothing
/// listens. The HUD, which has a place for it, gets none.
#[tokio::test]
async fn a_wake_refused_out_of_the_hud_is_explained() {
    let mut s = quiet();
    let mut told = Vec::new();
    for mode in [VoiceMode::Ptt, VoiceMode::Muted] {
        match mode {
            VoiceMode::Muted => mute(&s, true).await,
            _ => assert_eq!(push_to_talk(&s, true).await, CommandOutcome::Accepted),
        }
        published(&mut s);
        assert_eq!(send(&s, Command::ListenWake).await, closed(mode));
        assert_eq!(published(&mut s), []);
        let refused = s.orchestrator.try_handle_unseen(Command::ListenWake).await;
        assert_eq!(refused, Ok(closed(mode)));
        told.extend(published(&mut s).into_iter().map(|event| match event {
            Event::Notice { notice } => notice.text,
            other => panic!("not a notice: {other:?}"),
        }));
    }
    assert!(told[0].contains("maintiens Espace"), "{told:?}");
    assert!(told[1].contains("micro est coupé"), "{told:?}");
}

#[tokio::test]
async fn in_push_to_talk_only_the_key_opens_the_listening() {
    let mut s = quiet();
    let _listener = s.orchestrator.listen().unwrap();
    assert_eq!(push_to_talk(&s, true).await, CommandOutcome::Accepted);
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
    s.voice.emit(VoiceEvent::Released { press: 1 });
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
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    assert_eq!(key(&s, true).await, CommandOutcome::Accepted);
    let conversation = s.orchestrator.session().id;

    mute(&s, true).await;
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
        send(&s, Command::VoiceMute { muted: true }),
        send(&s, Command::VoiceMute { muted: false }),
        send(&s, Command::VoiceMute { muted: true }),
    );
    assert_eq!([a, b, c], [(); 3].map(|()| CommandOutcome::Accepted));
    assert_eq!(s.voice.mode(), VoiceMode::Muted);
    assert_eq!(s.orchestrator.voice_mode(), VoiceMode::Muted);
    assert_eq!(
        modes(&mut s),
        [VoiceMode::Muted, VoiceMode::Listen, VoiceMode::Muted]
    );
}
