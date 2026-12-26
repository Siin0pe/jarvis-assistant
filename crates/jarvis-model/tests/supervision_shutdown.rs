//! Stopping llama-server and the protections of a stop: a cancelled start,
//! a frozen server, a kill that fails and a profile switch.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fake_server.rs"]
mod fake_server;
#[path = "support/logs.rs"]
mod logs;
#[path = "support/setup.rs"]
mod setup;

use std::sync::Arc;
use std::time::Duration;

use fake_server::Answer;
use jarvis_protocol::{ModelError, ModelHealth, ModelServer};
use setup::{free_port, profile, setup, timings, wait_for};

#[tokio::test]
async fn stop_cancels_a_start_still_loading() {
    let mut timings = timings();
    timings.start_timeout = Duration::from_secs(30);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let manager = Arc::new(s.manager);

    let starting = {
        let manager = Arc::clone(&manager);
        let profile = s.profile.clone();
        tokio::spawn(async move { manager.start(&profile).await })
    };
    let mut updates = manager.health_updates();
    wait_for(&mut updates, |h| *h == ModelHealth::Starting).await;
    while s.fake.launches() == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    tokio::time::timeout(Duration::from_secs(2), manager.stop())
        .await
        .expect("stop waited for the start to finish")
        .unwrap();
    assert!(starting.await.unwrap().is_err());
    assert_eq!(manager.health().await, ModelHealth::Stopped);
    assert_eq!(s.fake.state().kills, 1);
}

#[tokio::test]
async fn stop_does_not_wait_for_a_frozen_server() {
    let mut timings = timings();
    timings.health_interval = Duration::from_secs(2);
    let s = setup(timings);
    s.manager.start(&s.profile).await.unwrap();

    // The next check starts within 2 s and gets no answer for 2 s.
    s.fake.state().answer = Answer::Hang;
    tokio::time::sleep(Duration::from_millis(2300)).await;

    tokio::time::timeout(Duration::from_millis(500), s.manager.stop())
        .await
        .expect("stop waited for the health check")
        .unwrap();
    assert_eq!(s.manager.health().await, ModelHealth::Stopped);
}

/// `stop` with no supervisor still tells every listener that the server is
/// stopped: a client that missed the initial state asks again this way.
#[tokio::test]
async fn stop_before_any_start_publishes_stopped() {
    let s = setup(timings());
    let mut updates = s.manager.health_updates();
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Stopped);

    s.manager.stop().await.unwrap();
    assert!(
        updates.has_changed().unwrap(),
        "stopping a manager that never started published nothing"
    );
}

/// A program that cannot be started at all (missing file, no rights) is a
/// launch error that names the program, not a health-check timeout.
#[tokio::test]
async fn a_launcher_error_names_the_program() {
    let s = setup(timings());
    s.fake.state().fail_launch = true;

    let error = s.manager.start(&s.profile).await.unwrap_err();
    let ModelError::Start(reason) = error else {
        panic!("not a start error: {error}");
    };
    assert!(reason.contains("cannot launch"), "{reason}");
    assert!(reason.contains("llama-server.exe"), "{reason}");
    assert!(matches!(s.manager.health().await, ModelHealth::Down { .. }));
}

/// A start cancelled before `/health` answers says so, rather than passing
/// for a start failure or a timeout.
#[tokio::test]
async fn a_start_cancelled_before_ready_says_cancelled() {
    let mut timings = timings();
    timings.start_timeout = Duration::from_secs(30);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let manager = Arc::new(s.manager);

    let starting = {
        let manager = Arc::clone(&manager);
        let profile = s.profile.clone();
        tokio::spawn(async move { manager.start(&profile).await })
    };
    let mut updates = manager.health_updates();
    wait_for(&mut updates, |h| *h == ModelHealth::Starting).await;
    while s.fake.launches() == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    manager.stop().await.unwrap();
    let error = starting.await.unwrap().unwrap_err();
    assert!(matches!(error, ModelError::Cancelled), "{error}");
}

/// A kill that fails has nothing else to do than say so: the launch still
/// fails with its own reason, and the failure is logged with the kill error.
#[tokio::test]
async fn a_kill_that_fails_is_logged_and_the_start_still_fails() {
    let (captured, _guard) = logs::Captured::start();
    let mut timings = timings();
    timings.start_timeout = Duration::from_millis(200);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    s.fake.state().kill_fails = true;

    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(matches!(error, ModelError::NotReady(_)), "{error}");
    assert_eq!(s.fake.state().kills, 1);
    let text = captured.text();
    assert!(text.contains("cannot kill llama-server"), "{text}");
}

/// A `stop` whose kill fails says so and never claims the server stopped:
/// the process may still hold its port and its memory.
#[tokio::test]
async fn stop_reports_a_server_that_cannot_be_killed() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.fake.state().kill_fails = true;

    let error = s.manager.stop().await.unwrap_err();
    assert!(
        matches!(&error, ModelError::Stop(reason) if reason.contains("cannot kill")),
        "{error}"
    );
    assert_eq!(s.fake.state().kills, 1);
    let health = s.manager.health().await;
    assert!(matches!(health, ModelHealth::Down { .. }), "{health:?}");
    assert_eq!(s.manager.endpoint().await, None);
}

/// A profile switch whose previous server cannot be killed reports it, and
/// does not start the new one on a port the old one may still hold.
#[tokio::test]
async fn a_profile_switch_reports_a_server_that_cannot_be_killed() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.fake.state().kill_fails = true;
    let other = profile(free_port());

    let error = s.manager.start(&other).await.unwrap_err();
    assert!(matches!(error, ModelError::Stop(_)), "{error}");
    assert_eq!(s.fake.launches(), 1);
    assert!(matches!(s.manager.health().await, ModelHealth::Down { .. }));
}

/// Stopping the manager while a profile switch waits for the previous
/// server's kill must not wait for that kill: a process that never dies
/// could otherwise keep Jarvis from closing.
#[tokio::test]
async fn stop_does_not_wait_for_the_kill_of_a_switch() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let manager = Arc::new(s.manager);
    let release = s.fake.hold_next_kill();
    let other = profile(free_port());
    let switching = {
        let manager = Arc::clone(&manager);
        tokio::spawn(async move { manager.start(&other).await })
    };
    // The switch is inside the previous server's kill once it counts one.
    tokio::time::timeout(Duration::from_secs(2), async {
        while s.fake.state().kills == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the switch never killed the previous server");

    tokio::time::timeout(Duration::from_millis(300), manager.stop())
        .await
        .expect("stop waited for the kill of a profile switch")
        .unwrap();
    assert_eq!(manager.health().await, ModelHealth::Stopped);

    release.send(()).unwrap();
    let error = switching.await.unwrap().unwrap_err();
    assert!(matches!(error, ModelError::Cancelled), "{error}");
    assert_eq!(s.fake.launches(), 1);
}

/// Replacing a start still loading cancels it: a cancelled launch is not a
/// failure, so no `down` state reaches the HUD for it.
#[tokio::test]
async fn a_replaced_start_is_never_reported_down() {
    let (captured, _guard) = logs::Captured::start();
    let mut timings = timings();
    timings.start_timeout = Duration::from_secs(30);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let manager = Arc::new(s.manager);

    let starting = {
        let manager = Arc::clone(&manager);
        let profile = s.profile.clone();
        tokio::spawn(async move { manager.start(&profile).await })
    };
    let mut updates = manager.health_updates();
    wait_for(&mut updates, |h| *h == ModelHealth::Starting).await;
    while s.fake.launches() == 0 {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    s.fake.state().answer = Answer::Ok;
    manager.start(&s.profile).await.unwrap();
    assert_eq!(manager.health().await, ModelHealth::Ready);
    assert!(starting.await.unwrap().is_err());

    let text = captured.text();
    let down = captured
        .lines()
        .iter()
        .any(|line| line["fields"]["state"] == "down");
    assert!(!down, "a cancelled start was reported down: {text}");
}

/// The end of Jarvis: a restart owed to a setting is asked once the stop has
/// cancelled the load it waited for, and must not leave a server behind.
#[tokio::test]
async fn nothing_starts_after_a_close() {
    let mut timings = timings();
    timings.start_timeout = Duration::from_secs(30);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let manager = Arc::new(s.manager);
    let loading = {
        let manager = Arc::clone(&manager);
        let profile = s.profile.clone();
        tokio::spawn(async move {
            let first = manager.start(&profile).await;
            // As the profile manager does for a choice made meanwhile.
            (first, manager.start(&profile).await)
        })
    };
    while s.fake.launches() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    manager.close().await.unwrap();
    let (first, second) = tokio::time::timeout(Duration::from_secs(2), loading)
        .await
        .expect("a server was started after the close")
        .unwrap();
    assert!(matches!(first, Err(ModelError::Cancelled)), "{first:?}");
    assert!(matches!(second, Err(ModelError::Cancelled)), "{second:?}");
    assert_eq!(s.fake.launches(), 1);
    assert_eq!(manager.health().await, ModelHealth::Stopped);
}
