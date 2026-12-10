//! The orchestrator as the update sees the turns (JAR-36): `between_turns`
//! runs its work only when no turn runs, and holds every new turn back until
//! the work ends.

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
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jarvis_core::Turns;
use jarvis_protocol::TurnStatus;
use support::{DrivenEngine, ask, done, setup_engine, until_ended};
use tokio::sync::oneshot;

#[tokio::test]
async fn nothing_runs_while_a_turn_is_running() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, _events) = setup_engine(engine);
    orchestrator.submit(ask("raconte")).await;

    let ran = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&ran);
    let work = Box::pin(async move { flag.store(true, Ordering::SeqCst) });
    assert!(!orchestrator.between_turns(work).await, "a turn is running");
    assert!(!ran.load(Ordering::SeqCst), "the work must not start");
}

#[tokio::test]
async fn a_new_turn_waits_for_the_work_and_then_starts() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events) = setup_engine(engine.clone());
    let first = orchestrator.submit(ask("un")).await;
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &first).await;

    // The work holds until the test lets it go.
    let (release, released) = oneshot::channel::<()>();
    let (started, work_started) = oneshot::channel::<()>();
    let work = Box::pin(async move {
        started.send(()).unwrap();
        released.await.unwrap();
    });
    let holder = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.between_turns(work).await })
    };
    work_started.await.unwrap();

    // A request made meanwhile does not start: it waits for the work.
    let waiting = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.submit(ask("deux")).await })
    };
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!waiting.is_finished(), "the turn started during the work");

    release.send(()).unwrap();
    assert!(holder.await.unwrap(), "the work ran");
    tokio::time::timeout(Duration::from_secs(5), waiting)
        .await
        .expect("the turn starts once the work ended")
        .unwrap();
}
