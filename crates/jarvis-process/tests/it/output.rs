//! Contract tests of `Child::wait`: how the process ended, apart from the
//! last line of its error output, which may hold user content; and the rule
//! that its error output is always read, so the pipe never blocks it.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

use crate::support::child;
use crate::support::child::{shell, until_exists};

use jarvis_process::{Child, Pipes, Program};

#[cfg(unix)]
async fn wait_within(child: &mut Child) -> jarvis_process::ProcessExit {
    tokio::time::timeout(std::time::Duration::from_secs(10), child.wait())
        .await
        .unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn an_exit_status_is_reported() {
    let mut child = Child::spawn(shell("exit 3"), Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert!(exit.status.contains("exit status: 3"), "{}", exit.status);
}

#[cfg(unix)]
#[tokio::test]
async fn a_zero_exit_status_is_reported() {
    let mut child = Child::spawn(shell("exit 0"), Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
}

#[cfg(unix)]
#[tokio::test]
async fn the_last_message_of_the_error_output_is_kept() {
    let program = shell("echo first >&2; echo boom >&2");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert_eq!(exit.last_error_line.as_deref(), Some("boom"));
}

#[cfg(unix)]
#[tokio::test]
async fn a_child_with_no_error_output_has_no_line() {
    let mut child = Child::spawn(shell("exit 0"), Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert_eq!(exit.last_error_line, None);
}

#[cfg(unix)]
#[tokio::test]
async fn a_message_without_a_trailing_newline_is_kept() {
    let program = shell("printf boom >&2");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert_eq!(exit.last_error_line.as_deref(), Some("boom"));
}

#[cfg(unix)]
#[tokio::test]
async fn blank_lines_after_the_message_keep_it() {
    let program = shell(r"printf 'boom\n\n \n' >&2");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert_eq!(exit.last_error_line.as_deref(), Some("boom"));
}

#[cfg(unix)]
#[tokio::test]
async fn a_carriage_return_before_the_newline_is_not_kept() {
    let program = shell(r"printf 'boom\r\n' >&2");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert_eq!(exit.last_error_line.as_deref(), Some("boom"));
}

#[cfg(unix)]
#[tokio::test]
async fn the_error_output_past_a_pipe_is_read() {
    // More than a pipe holds: a reader that stopped would block the child.
    let program = shell("head -c 1000000 /dev/zero | tr '\\0' x >&2; printf '\\nlast line\\n' >&2");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
    assert_eq!(exit.last_error_line.as_deref(), Some("last line"));
}

/// A line without a newline stops growing at 64 KiB: the end of the line is
/// kept, so a child that never writes a newline cannot grow Jarvis's memory
/// (AGENTS.md, « Read a child's output as bytes … with a bound on what is
/// kept of a line »).
#[cfg(unix)]
#[tokio::test]
async fn a_line_longer_than_the_bound_keeps_its_end() {
    let program = shell("head -c 70000 /dev/zero | tr '\\0' a >&2; printf 'END\\n' >&2");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
    let line = exit.last_error_line.expect("the long line is kept");
    assert_eq!(line.len(), 64 * 1024, "the line is not bounded to 64 KiB");
    assert!(line.ends_with("END"), "the line's end was lost");
    assert!(
        line[..line.len() - 3].bytes().all(|byte| byte == b'a'),
        "the kept line is not the end of the output"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_child_that_writes_only_to_its_output_has_no_error_line() {
    let program = shell("printf 'x%.0s' 1 2 3 >&1; exit 0");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert_eq!(exit.last_error_line, None);
}

#[cfg(unix)]
#[tokio::test]
async fn waiting_twice_reports_the_same_exit() {
    let program = shell("echo boom >&2; exit 6");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let first = wait_within(&mut child).await;
    let second = wait_within(&mut child).await;
    assert_eq!(first.status, second.status);
    assert_eq!(first.last_error_line, second.last_error_line);
    assert_eq!(second.last_error_line.as_deref(), Some("boom"));
}

#[cfg(unix)]
#[tokio::test]
async fn a_partial_line_is_kept_when_the_child_is_killed() {
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("written");
    let program = child::shell_with(r#"printf 'boom' >&2; : > "$0"; sleep 30"#, &[&marker]);
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    assert!(until_exists(&marker).await, "the line was not written");
    child.kill().await.unwrap();
    let exit = wait_within(&mut child).await;
    assert!(exit.status.contains("signal: 9"), "{}", exit.status);
    assert_eq!(exit.last_error_line.as_deref(), Some("boom"));
}

/// A byte that is not UTF-8 does not end the reading: the rest of the
/// output is read, and the last line is reported, decoded lossily.
#[cfg(unix)]
#[tokio::test]
async fn a_child_past_invalid_utf8_ends_normally_with_its_last_line() {
    let mut program = Program::new("sh");
    program.args = vec![
        "-c".into(),
        "printf 'boom \\377\\n' >&2; head -c 70000 /dev/zero | tr '\\0' x >&2; printf '\\nlast line\\n' >&2".into(),
    ];
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = wait_within(&mut child).await;
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
    assert_eq!(exit.last_error_line.as_deref(), Some("last line"));
}

/// A wait dropped while the error output is still read keeps the last
/// line for the next wait (a `select!` racing the exit with a closed
/// connection drops it there).
#[cfg(unix)]
#[tokio::test]
async fn a_wait_dropped_mid_way_keeps_the_last_error_line() {
    let mut program = Program::new("sh");
    // The background `sleep` holds the error output open until `reap`
    // kills the group: the reader is still pending when the process is
    // reaped, and the wait is dropped right there.
    program.args = vec![
        "-c".into(),
        "echo first >&2; echo boom >&2; sleep 30 & exit 3".into(),
    ];
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = loop {
        // Each attempt polls the wait once, then drops it.
        match tokio::time::timeout(std::time::Duration::ZERO, child.wait()).await {
            Ok(exit) => break exit,
            Err(_elapsed) => {}
        }
        tokio::task::yield_now().await;
    };
    assert_eq!(exit.last_error_line.as_deref(), Some("boom"));
    assert!(exit.status.contains('3'), "{}", exit.status);
    // Asked again: the same line.
    assert_eq!(child.wait().await.last_error_line.as_deref(), Some("boom"));
}
