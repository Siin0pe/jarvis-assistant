//! The health checks of a ready server: a degraded state, the failure count,
//! a refused connection, a frozen check, and the names the states get in the
//! logs.

use crate::support::fake_server::Answer;
use crate::support::logs;
use crate::support::setup::{self, setup, timings, wait_for};

use jarvis_protocol::{ModelHealth, ModelServer};

/// The reason of the published `degraded` state.
async fn degraded_reason(s: &setup::Setup) -> String {
    match s.manager.health().await {
        ModelHealth::Degraded { reason } => reason,
        other => panic!("not degraded: {other:?}"),
    }
}

#[tokio::test]
async fn a_degraded_state_carries_the_check_reason() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().answer = Answer::Broken;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    let reason = degraded_reason(&s).await;
    assert!(reason.contains("500 Internal Server Error"), "{reason}");
    // While degraded the endpoint is still the server's: a turn may try.
    assert!(s.manager.endpoint().await.is_some());
}

/// The task ends on a kill that fails: `degraded` would stay for ever, with
/// an endpoint a silent request would then withdraw for nobody to restart.
#[tokio::test]
async fn a_failed_server_that_cannot_be_killed_is_down() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().kill_fails = true;
    s.fake.state().answer = Answer::Broken;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Down { .. })).await;

    assert_eq!(s.manager.endpoint().await, None);
}

/// Three failed checks in a row restart the server. A check that answers
/// again in between starts the count over: two failures, a success, then two
/// more must not count as four.
#[tokio::test]
async fn the_health_failure_count_starts_again_after_a_good_check() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().polls_left = 2;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;

    s.fake.state().polls_left = 2;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;

    assert_eq!(
        s.fake.launches(),
        1,
        "two rounds of two failed checks restarted the server"
    );
}

#[tokio::test]
async fn a_refused_health_check_is_a_failed_check() {
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().answer = Answer::Refuse;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    let reason = degraded_reason(&s).await;
    assert!(reason.contains("health check failed"), "{reason}");
}

#[tokio::test]
async fn a_frozen_health_check_times_out() {
    let mut timings = timings();
    timings.health_interval = std::time::Duration::from_millis(100);
    let s = setup(timings);
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();

    s.fake.state().answer = Answer::Hang;
    // The probe's own timeout is the check interval: without it the state
    // never moves and the wait fails.
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
}

#[tokio::test]
async fn every_state_is_logged_under_its_serialized_name() {
    let (captured, _guard) = logs::Captured::start();

    let s = setup(timings());
    let mut updates = s.manager.health_updates();
    s.manager.start(&s.profile).await.unwrap();
    s.fake.state().answer = Answer::Broken;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;
    s.manager.stop().await.unwrap();

    // A launch that exits at once publishes `down`.
    let failing = setup(timings());
    failing.fake.state().exit_after = Some(0);
    assert!(failing.manager.start(&failing.profile).await.is_err());

    let lines = captured.lines();
    let states: Vec<&str> = lines
        .iter()
        .filter(|line| line["fields"]["message"] == "model server state")
        .filter_map(|line| line["fields"]["state"].as_str())
        .collect();
    for state in ["stopped", "starting", "ready", "degraded", "down"] {
        assert!(
            states.contains(&state),
            "{state} was not logged under its name: {states:?}"
        );
    }
}

/// The `degraded` line tells what is wrong, in a field of its own: a turn's
/// card and the logs can say why the model is slow to answer.
#[tokio::test]
async fn a_degraded_state_logs_its_reason() {
    let (captured, _guard) = logs::Captured::start();
    let s = setup(timings());
    s.manager.start(&s.profile).await.unwrap();
    let mut updates = s.manager.health_updates();
    s.fake.state().answer = Answer::Broken;
    wait_for(&mut updates, |h| matches!(h, ModelHealth::Degraded { .. })).await;

    let lines = captured.lines();
    let degraded = lines
        .iter()
        .find(|line| line["fields"]["state"] == "degraded")
        .unwrap_or_else(|| panic!("no degraded line: {}", captured.text()));
    let reason = degraded["fields"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("500 Internal Server Error"), "{reason}");
}
