//! The update of Jarvis: a check at start and every 6 hours while
//! the setting is on, a download in the background reported as
//! `update.state`, an install that never cuts a turn, a build without a key
//! that says `unavailable` once, and a signature refused that says `failed`.
//! On tokio's paused clock, with a fake updater.
#[path = "support/update.rs"]
mod support;

use support::{Found, ready, rig, settle, until_ready};

use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_core::CHECK_EVERY;
use jarvis_protocol::{
    Command, Event, LatencyStats, TurnId, TurnStatus, UpdateChannel, UpdateState,
};
#[tokio::test(start_paused = true)]
async fn the_check_follows_the_channel_in_the_settings() {
    let rig = rig(vec![Found::Nothing]);
    *rig.channel.lock() = UpdateChannel::Beta;
    rig.manager.start().await;
    settle().await;
    assert_eq!(rig.updater.channel(), Some(UpdateChannel::Beta));
}

#[tokio::test(start_paused = true)]
async fn a_newer_version_downloads_in_the_background_and_is_ready() {
    let mut rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    let states = rig.states();
    assert_eq!(states.first(), Some(&UpdateState::Checking), "{states:?}");
    assert!(
        states.contains(&UpdateState::Downloading {
            version: "0.1.1".into(),
            done_bytes: jarvis_protocol::Bytes::new(10),
            total_bytes: Some(jarvis_protocol::Bytes::new(10)),
        }),
        "{states:?}"
    );
    assert_eq!(states.last(), Some(&ready("0.1.1")), "{states:?}");
    assert_eq!(rig.manager.state(), ready("0.1.1"));
    // Kept for the first start of that version.
    assert_eq!(
        *rig.notes.kept.lock(),
        [("0.1.1".to_owned(), "Nouveautés".to_owned())]
    );
    // Nothing is installed by the check itself.
    assert!(rig.log.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_check_runs_at_start_then_every_six_hours() {
    let mut rig = rig(vec![Found::Nothing]);
    rig.manager.start().await;
    settle().await;
    assert_eq!(rig.updater.checks(), 1);
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::UpToDate {
            checked_at_ms: Some(jarvis_protocol::Timestamp::new(1_000))
        })
    );
    tokio::time::advance(CHECK_EVERY.saturating_sub(Duration::from_secs(1))).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "not before six hours");
    tokio::time::advance(Duration::from_secs(2)).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 2);
}

#[tokio::test(start_paused = true)]
async fn the_setting_turns_the_periodic_check_off_but_not_the_button() {
    let mut rig = rig(vec![Found::Nothing]);
    rig.auto.store(false, Ordering::SeqCst);
    rig.manager.start().await;
    settle().await;
    tokio::time::advance(CHECK_EVERY * 2).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 0, "no check while the setting is off");
    rig.manager.try_handle(Command::UpdateCheck).unwrap();
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "update.check is asked for");
    assert_eq!(rig.states().len(), 2, "checking, then up to date");
}

#[tokio::test(start_paused = true)]
async fn a_build_without_a_key_says_unavailable_once_and_is_left_alone() {
    let mut rig = rig(vec![Found::Unavailable]);
    rig.manager.start().await;
    settle().await;
    tokio::time::advance(CHECK_EVERY * 3).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "never asked again");
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::Unavailable {
            reason: "no update key".into()
        })
    );
    // The button says it again, without asking the updater.
    rig.manager.try_handle(Command::UpdateCheck).unwrap();
    settle().await;
    assert_eq!(rig.updater.checks(), 1);
    assert_eq!(
        rig.states(),
        [UpdateState::Unavailable {
            reason: "no update key".into()
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_signature_refused_is_failed_and_the_next_check_tries_again() {
    let mut rig = rig(vec![Found::BadSignature, Found::Version("0.1.1")]);
    rig.manager.start().await;
    settle().await;
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::Failed {
            reason: "invalid signature".into()
        })
    );
    assert!(rig.notes.kept.lock().is_empty(), "nothing is kept");
    tokio::time::advance(CHECK_EVERY + Duration::from_secs(1)).await;
    // The notes of the version found are kept on the blocking pool: wait
    // for `Ready`, never for a count of yields.
    until_ready(&rig).await;
    assert_eq!(rig.states().last(), Some(&ready("0.1.1")));
}

#[tokio::test(start_paused = true)]
async fn an_endpoint_that_fails_is_failed_not_unavailable() {
    let mut rig = rig(vec![Found::CheckFails]);
    rig.manager.start().await;
    settle().await;
    assert_eq!(
        rig.states().last(),
        Some(&UpdateState::Failed {
            reason: "HTTP status 404".into()
        })
    );
    tokio::time::advance(CHECK_EVERY + Duration::from_secs(1)).await;
    settle().await;
    assert_eq!(rig.updater.checks(), 2, "a failure is retried");
}

#[tokio::test(start_paused = true)]
async fn the_install_waits_for_the_turn_to_end_and_flushes_first() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.turns.busy.store(true, Ordering::SeqCst);
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    assert!(
        rig.log.lock().is_empty(),
        "nothing is flushed or installed during a turn: {:?}",
        rig.log.lock()
    );
    // The turn ends: the install goes on.
    rig.turns.busy.store(false, Ordering::SeqCst);
    rig.bus.publish(
        Some(TurnId::new("turn-1")),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    settle().await;
    assert_eq!(*rig.log.lock(), ["flush", "install", "restart"]);
}

#[tokio::test(start_paused = true)]
async fn a_check_does_not_start_while_a_version_waits_to_be_installed() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    assert_eq!(rig.manager.state(), ready("0.1.1"));
    assert_eq!(rig.updater.checks(), 1);
    rig.manager.try_handle(Command::UpdateCheck).unwrap();
    settle().await;
    assert_eq!(rig.updater.checks(), 1, "a version is already downloaded");
    assert_eq!(rig.manager.state(), ready("0.1.1"));
}

#[tokio::test(start_paused = true)]
async fn two_install_requests_while_one_waits_install_once() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.turns.busy.store(true, Ordering::SeqCst);
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    rig.turns.busy.store(false, Ordering::SeqCst);
    rig.bus.publish(
        Some(TurnId::new("turn-1")),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    settle().await;
    assert_eq!(*rig.log.lock(), ["flush", "install", "restart"]);
}

#[tokio::test(start_paused = true)]
async fn an_install_with_nothing_downloaded_does_nothing() {
    let rig = rig(vec![Found::Nothing]);
    rig.manager.start().await;
    settle().await;
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    assert!(rig.log.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_downloaded_version_is_installed_at_exit_without_a_restart() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.manager.install_on_exit().await;
    assert_eq!(*rig.log.lock(), ["install"]);
}

#[tokio::test(start_paused = true)]
async fn the_end_of_jarvis_waits_for_the_install_under_way_and_restarts_nothing() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    let release = rig.updater.hold_install();
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    let mut exit = std::pin::pin!(rig.manager.install_on_exit());
    let early = tokio::time::timeout(Duration::from_secs(1), &mut exit).await;
    assert!(early.is_err(), "quit while the package is written");
    release.send(()).unwrap();
    exit.await;
    settle().await;
    assert_eq!(*rig.log.lock(), ["flush", "install"]);
}

#[tokio::test(start_paused = true)]
async fn an_install_ending_while_jarvis_stops_restarts_nothing() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    let release = rig.updater.hold_install();
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    // The plugins and the model server still stop: `install_on_exit` is not
    // reached yet.
    rig.manager.quitting();
    release.send(()).unwrap();
    settle().await;
    assert_eq!(*rig.log.lock(), ["flush", "install"]);
}

#[tokio::test(start_paused = true)]
async fn an_install_waiting_for_a_turn_is_left_to_the_end_of_jarvis() {
    let rig = rig(vec![Found::Version("0.1.1")]);
    rig.manager.start().await;
    until_ready(&rig).await;
    rig.turns.busy.store(true, Ordering::SeqCst);
    rig.manager.try_handle(Command::UpdateInstall).unwrap();
    settle().await;
    rig.turns.busy.store(false, Ordering::SeqCst);
    rig.manager.quitting();
    // The turn the end of Jarvis interrupts.
    rig.bus.publish(
        Some(TurnId::new("turn-1")),
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    settle().await;
    assert!(rig.log.lock().is_empty(), "{:?}", rig.log.lock());
}

#[tokio::test(start_paused = true)]
async fn nothing_is_installed_at_exit_when_nothing_was_downloaded() {
    let rig = rig(vec![Found::Nothing]);
    rig.manager.start().await;
    settle().await;
    rig.manager.install_on_exit().await;
    assert!(rig.log.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_notes_of_the_version_just_installed_show_once_at_its_start() {
    let mut rig = rig(vec![Found::Nothing]);
    *rig.notes.waiting.lock() = Some(("0.1.0".to_owned(), "Les nouveautés".to_owned()));
    rig.manager.start().await;
    settle().await;
    let states = rig.states();
    assert_eq!(
        states.first(),
        Some(&UpdateState::Installed {
            version: "0.1.0".into(),
            notes: "Les nouveautés".into()
        }),
        "{states:?}"
    );
    assert!(rig.notes.waiting.lock().is_none(), "taken, so shown once");
}

#[tokio::test(start_paused = true)]
async fn notes_kept_for_another_version_are_not_shown() {
    let mut rig = rig(vec![Found::Nothing]);
    *rig.notes.waiting.lock() = Some(("9.9.9".to_owned(), "Plus tard".to_owned()));
    rig.manager.start().await;
    settle().await;
    assert!(
        !rig.states()
            .iter()
            .any(|state| matches!(state, UpdateState::Installed { .. }))
    );
}
