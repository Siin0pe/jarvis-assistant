//! Contract tests of `Child::output`: a program run to its end, both outputs
//! kept up to a bound, and a run nobody waits for any more killed.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

use crate::support::child::{WRITE_PID, read_pid, shell, shell_with, until_gone};

use std::time::Duration;

use jarvis_process::Child;

#[tokio::test]
async fn both_outputs_and_the_status_come_back() {
    let output = Child::output(shell("echo out; echo err >&2; exit 3"), 1_024)
        .await
        .unwrap();
    assert_eq!(output.stdout, "out\n");
    assert_eq!(output.stderr, "err\n");
    assert_eq!(output.status.code(), Some(3));
}

#[tokio::test]
async fn what_passes_the_bound_is_dropped_and_blocks_nothing() {
    // Past a pipe's 64 KiB: a reader that stopped at the bound would leave
    // the program blocked on its write.
    let output = tokio::time::timeout(
        Duration::from_secs(10),
        Child::output(shell("head -c 300000 /dev/zero | tr '\\0' x"), 10),
    )
    .await
    .expect("the program ends")
    .unwrap();
    assert_eq!(output.stdout, "x".repeat(10));
    assert!(output.status.success());
}

#[tokio::test]
async fn a_process_left_behind_does_not_block_the_run() {
    // The `sleep` holds both outputs for 30 s unless the exit kills it.
    let output = tokio::time::timeout(
        Duration::from_secs(10),
        Child::output(shell("sleep 30 & echo out; exit 0"), 1_024),
    )
    .await
    .expect("the run ends with its program")
    .unwrap();
    assert_eq!(output.stdout, "out\n");
    assert!(output.status.success());
}

#[tokio::test]
async fn a_run_dropped_midway_is_killed() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pid");
    let script = format!("sleep 30 & PID=$!; {WRITE_PID}; wait");
    let run = Child::output(shell_with(&script, &[&file]), 10);
    let pid = tokio::select! {
        _ = run => panic!("the program ended"),
        pid = read_pid(&file) => pid,
    };
    assert!(until_gone(pid).await);
}
