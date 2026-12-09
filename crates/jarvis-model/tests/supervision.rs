//! Supervision of llama-server against a fake server: no binary, no GPU.
//!
//! The fake launcher answers `/health` on the requested port as scripted and
//! lets a test make the "process" crash.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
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

use fake_server::{Answer, ERROR_LINE};
use jarvis_protocol::{ModelError, ModelHealth, ModelServer};
use setup::{free_port, profile, setup, timings, wait_for, wait_relaunched};

#[tokio::test]
async fn start_waits_for_health_and_gives_a_keyed_endpoint() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(s.manager.health().await, ModelHealth::Ready);

    let endpoint = s.manager.endpoint().await.unwrap();
    assert_eq!(endpoint.base_url, s.profile.base_url);
    let launched = s.fake.state().launches[0].clone();
    assert_eq!(endpoint.api_key.as_deref(), Some(launched.api_key.as_str()));
    assert_eq!(launched.api_key.len(), 64);
}

#[tokio::test]
async fn start_fails_when_the_process_exits_while_loading() {
    let s = setup(timings());
    s.fake.state().exit_after = Some(0);
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(matches!(error, ModelError::Start(_)), "{error}");
    assert!(matches!(s.manager.health().await, ModelHealth::Down { .. }));
    assert_eq!(s.manager.endpoint().await, None);
}

#[tokio::test]
async fn start_gives_up_when_health_never_answers_and_kills_the_process() {
    let mut timings = timings();
    timings.start_timeout = Duration::from_millis(300);
    let s = setup(timings);
    s.fake.state().answer = Answer::Loading;
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(matches!(error, ModelError::NotReady(_)), "{error}");
    assert_eq!(s.fake.state().kills, 1);
    assert!(matches!(s.manager.health().await, ModelHealth::Down { .. }));
}

#[tokio::test]
async fn a_bad_profile_is_refused_without_launching() {
    let s = setup(timings());
    let mut remote = s.profile.clone();
    remote.base_url = "http://192.168.1.2:8080".into();
    let mut missing = s.profile.clone();
    missing.model = "absent.gguf".into();
    for profile in [remote, missing] {
        assert!(s.manager.start(&profile).await.is_err());
    }
    assert_eq!(s.fake.launches(), 0);
}

#[tokio::test]
async fn a_busy_port_is_refused_without_launching() {
    let s = setup(timings());
    let port = s.profile.base_url.rsplit(':').next().unwrap();
    let _taken = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(error.to_string().contains("not free"), "{error}");
    assert_eq!(s.fake.launches(), 0);
}

#[tokio::test]
async fn a_crash_is_restarted_with_a_new_key() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let first_key = s.manager.endpoint().await.unwrap().api_key;
    let mut updates = s.manager.health_updates();

    s.fake.crash();
    wait_relaunched(&s, &mut updates, 2).await;

    assert_eq!(s.fake.launches(), 2);
    assert_ne!(s.manager.endpoint().await.unwrap().api_key, first_key);
}

#[tokio::test]
async fn gives_up_after_three_restarts() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.fake.state().exit_after = Some(1);
    let mut updates = s.manager.health_updates();

    s.fake.crash();
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Down { .. })).await;

    // The first launch, then three restarts.
    assert_eq!(s.fake.launches(), 4);
    let ModelHealth::Down { reason } = s.manager.health().await else {
        panic!("not down");
    };
    assert!(reason.contains("gave up after 3 restarts"), "{reason}");
    assert_eq!(s.manager.endpoint().await, None);
}

/// ADR-0013: llama-server's output may hold user content. Its last error
/// line reaches the `down` reason shown in the HUD, never a log line, at any
/// level: not after a crash, a failed restart, nor a start that fails.
#[tokio::test]
async fn the_last_error_line_reaches_the_down_reason_but_no_log() {
    let (logs, _guard) = logs::Captured::start();

    // A crash, then three restarts that exit while loading.
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.fake.state().exit_after = Some(1);
    let mut updates = s.manager.health_updates();
    s.fake.crash();
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Down { .. })).await;
    let ModelHealth::Down { reason } = s.manager.health().await else {
        panic!("not down");
    };
    assert!(reason.contains(ERROR_LINE), "{reason}");
    assert!(reason.contains("exit code: 3"), "{reason}");

    // A start that fails: its error is logged by the core's caller.
    let s = setup(timings());
    s.fake.state().exit_after = Some(0);
    let error = s.manager.start(&s.profile).await.unwrap_err();
    assert!(error.to_string().contains("exit code: 3"), "{error}");
    assert!(!error.to_string().contains(ERROR_LINE), "{error}");
    let ModelHealth::Down { reason } = s.manager.health().await else {
        panic!("not down");
    };
    assert!(reason.contains(ERROR_LINE), "{reason}");

    let text = logs.text();
    assert!(
        text.contains("llama-server failed"),
        "nothing captured: {text}"
    );
    assert!(text.contains("exit code: 3"), "{text}");
    assert!(!text.contains("stderr-marker-7f3a"), "{text}");
}

#[tokio::test]
async fn the_restart_count_starts_again_once_stable() {
    let mut timings = timings();
    timings.stable_after = Duration::from_millis(100);
    let s = setup(timings);
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    // Five crashes, each after a stable period: never down.
    for launches in 2..=6 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        s.fake.crash();
        wait_relaunched(&s, &mut updates, launches).await;
        assert_eq!(s.fake.launches(), launches);
    }
}

#[tokio::test]
async fn a_server_that_stops_answering_is_degraded_then_restarted() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().answer = Answer::Broken;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    // Keeps its endpoint while degraded.
    assert!(s.manager.endpoint().await.is_some());

    // Three failed checks in a row: killed and launched again, healthy.
    wait_for(&mut updates, |h| *h == ModelHealth::Starting).await;
    s.fake.state().answer = Answer::Ok;
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;
    assert_eq!(s.fake.launches(), 2);
    assert!(s.fake.state().kills >= 1);
}

#[tokio::test]
async fn one_failed_check_only_degrades() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().polls_left = 1;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;
    assert_eq!(s.fake.launches(), 1);
}

#[tokio::test]
async fn stop_kills_the_server() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    s.manager.stop().await.unwrap();
    assert_eq!(s.manager.health().await, ModelHealth::Stopped);
    assert_eq!(s.manager.endpoint().await, None);
    assert_eq!(s.fake.state().kills, 1);
    // Stopping again is fine.
    s.manager.stop().await.unwrap();
}

#[tokio::test]
async fn dropping_the_manager_kills_the_server() {
    // Jarvis closes without `stop`: the supervision task still sees its
    // cancel, and kills the process.
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let fake = s.fake.clone();
    drop(s);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while fake.state().kills == 0 && std::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(fake.state().kills, 1);
}

#[tokio::test]
async fn starting_another_profile_replaces_the_running_server() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let other = profile(free_port());
    s.manager.start(&other).await.unwrap();

    assert_eq!(s.fake.state().kills, 1);
    assert_eq!(s.fake.launches(), 2);
    assert_eq!(s.manager.endpoint().await.unwrap().base_url, other.base_url);
}

#[tokio::test]
async fn every_change_is_published() {
    let s = setup(timings());
    let mut updates = s.manager.health_updates();
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Stopped);
    s.manager.start(&s.profile).await.unwrap();
    assert!(updates.has_changed().unwrap());
    assert_eq!(*updates.borrow_and_update(), ModelHealth::Ready);
}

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
    assert!(
        matches!(&error, ModelError::Start(reason) if reason == "cancelled"),
        "{error}"
    );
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
    assert!(matches!(error, ModelError::Start(_)), "{error}");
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

/// The launch's checks (the model files' stats and the port's bind) are
/// blocking: they run on the blocking pool, never on a worker a slow network
/// share would freeze (JAR-243). The only blocking thread is held here until
/// the test releases it, so a start that did the checks inline would reach
/// the launcher before that, and one that waits for the pool cannot.
#[test]
fn the_launch_checks_run_on_the_blocking_pool() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .expect("a runtime");
    let (held, holding) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let holder = runtime.spawn_blocking(move || {
        held.send(()).expect("the test waits for the thread");
        released.recv().expect("the test releases the thread");
    });
    holding.recv().expect("the blocking thread is held");
    runtime.block_on(async {
        let s = Arc::new(setup(timings()));
        let starting = {
            let s = Arc::clone(&s);
            tokio::spawn(async move { s.manager.start(&s.profile).await })
        };
        // The pool is held: a check that blocked a worker would be done, and
        // the launcher reached, well within this pause.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            s.fake.launches(),
            0,
            "the launch did not wait for the blocking pool"
        );
        release.send(()).expect("the holder waits");
        starting.await.expect("the start task").expect("the start");
        assert_eq!(s.fake.launches(), 1);
        assert_eq!(s.manager.health().await, ModelHealth::Ready);
    });
    runtime.block_on(holder).expect("the holder");
}
