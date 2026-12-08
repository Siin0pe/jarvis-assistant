//! Contract tests of `Child::kill` and of the drop of a `Child`: the process
//! and every process it started stop; a process that already ended is no
//! error; and a wait that reaps the leader kills what it left behind.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

#[path = "support/child.rs"]
mod child;

use std::future::Future as _;
use std::task::Poll;
use std::time::Duration;

use jarvis_process::{Child, Pipes};

use child::{Reaper, WRITE_PID, alive, read_pid, shell, shell_with, until_gone};

/// A script leaving a `sleep` behind, whose id it writes to `$0`, then
/// waiting for it: the leader stays alive until it is killed.
fn leader_and_child() -> String {
    format!("sleep 30 & PID=$!; {WRITE_PID}; wait")
}

#[cfg(unix)]
#[tokio::test]
async fn kill_stops_a_running_process() {
    let mut child = Child::spawn(shell("sleep 30"), Pipes::Drained)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), child.kill())
        .await
        .expect("the kill ends a running process")
        .unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn kill_after_the_child_was_reaped_succeeds() {
    let mut child = Child::spawn(shell("exit 0"), Pipes::Drained).await.unwrap();
    let exit = child.wait().await;
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
    // A process that already exited is not an error, and the group is gone.
    tokio::time::timeout(Duration::from_secs(10), child.kill())
        .await
        .expect("the kill of a reaped child ends")
        .unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn killing_twice_is_not_an_error() {
    let mut child = Child::spawn(shell("sleep 30"), Pipes::Drained)
        .await
        .unwrap();
    child.kill().await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), child.kill())
        .await
        .expect("the second kill ends")
        .expect("the second kill is not an error");
}

#[cfg(unix)]
#[tokio::test]
async fn kill_kills_what_the_child_started() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pid");
    let mut child = Child::spawn(shell_with(&leader_and_child(), &[&file]), Pipes::Drained)
        .await
        .unwrap();
    let sleep = read_pid(&file).await;
    let _reaper = Reaper(sleep);
    assert!(alive(sleep).await, "the sleep did not start");

    tokio::time::timeout(Duration::from_secs(10), child.kill())
        .await
        .expect("the kill ends")
        .unwrap();
    // `sleep 30` runs 30 s: gone within 10 s means the group was killed.
    assert!(until_gone(sleep).await, "the sleep outlived its group");
}

#[cfg(unix)]
#[tokio::test]
async fn dropping_the_child_kills_what_it_started() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pid");
    let child = Child::spawn(shell_with(&leader_and_child(), &[&file]), Pipes::Drained)
        .await
        .unwrap();
    let sleep = read_pid(&file).await;
    let _reaper = Reaper(sleep);
    assert!(alive(sleep).await, "the sleep did not start");

    drop(child);
    assert!(until_gone(sleep).await, "the sleep outlived its group");
}

#[cfg(unix)]
#[tokio::test]
async fn a_wait_that_reaps_the_leader_kills_what_it_left() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pid");
    // The leader exits at once, leaving the `sleep` behind; the `sleep`
    // keeps the error output open, so a wait that did not kill it would
    // hang or return late.
    let script = format!("sleep 30 & PID=$!; {WRITE_PID}; exit 0");
    let mut child = Child::spawn(shell_with(&script, &[&file]), Pipes::Drained)
        .await
        .unwrap();
    let sleep = read_pid(&file).await;
    let _reaper = Reaper(sleep);

    let exit = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("the wait does not wait for the whole group");
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
    assert!(until_gone(sleep).await, "the sleep outlived its leader");
}

#[cfg(unix)]
#[tokio::test]
async fn a_start_whose_caller_stops_waiting_leaves_no_process() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("ran-on");
    // The leader writes the marker after a second, if nothing killed it.
    let program = shell_with(r#"sleep 1; : > "$0""#, &[&marker]);
    // Polled once, then dropped: on Linux, before the starter thread answers.
    // A timeout would wait for the next timer tick, and the start could end.
    let mut start = Box::pin(Child::spawn(program, Pipes::Drained));
    let first = std::future::poll_fn(|cx| Poll::Ready(start.as_mut().poll(cx))).await;
    drop(first);
    drop(start);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(
        !marker.exists(),
        "the process of an abandoned start outlived it"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_killed_child_reports_the_signal() {
    let mut child = Child::spawn(shell("sleep 30"), Pipes::Drained)
        .await
        .unwrap();
    child.kill().await.unwrap();
    let exit = child.wait().await;
    assert!(exit.status.contains("signal: 9"), "{}", exit.status);
}
