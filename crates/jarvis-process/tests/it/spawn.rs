//! Contract tests of `Child::spawn`: the program, its arguments and its
//! environment reach the child; a `Pipes` choice gives the caller its pipes;
//! and a start that cannot happen is an error.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

#[cfg(unix)]
use crate::support::child::{shell, shell_with};

#[cfg(unix)]
use std::ffi::OsString;

#[cfg(unix)]
use std::time::Duration;

use jarvis_process::{Child, Pipes, Program};

#[cfg(unix)]
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MISSING: &str = "jarvis-process-no-such-program-212";

#[tokio::test]
async fn a_missing_program_is_an_error() {
    // A path in an empty folder: no search, so `NotFound` on every system.
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join(MISSING);
    let error = Child::spawn(Program::new(&missing), Pipes::Drained)
        .await
        .expect_err("a missing program cannot start");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{error}");
}

#[tokio::test]
async fn a_program_missing_from_the_path_is_an_error() {
    // A bare name is searched in `PATH`. POSIX `execvp` reports `EACCES`
    // rather than `ENOENT` when a folder of `PATH` refused access on the way
    // (man execvp), as WSL's Windows folders do: only the error is certain.
    let started = Child::spawn(Program::new(MISSING), Pipes::Drained).await;
    assert!(started.is_err(), "a missing program cannot start");
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_without_the_execute_bit_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("not-executable");
    std::fs::write(&file, b"#!/bin/sh\nexit 0\n").unwrap();
    let error = Child::spawn(Program::new(&file), Pipes::Drained)
        .await
        .expect_err("a file without the execute bit cannot start");
    assert_eq!(
        error.kind(),
        std::io::ErrorKind::PermissionDenied,
        "{error}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_directory_is_not_a_program() {
    let dir = tempfile::tempdir().unwrap();
    let error = Child::spawn(Program::new(dir.path()), Pipes::Drained)
        .await
        .expect_err("a directory cannot start");
    assert!(
        matches!(
            error.kind(),
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::IsADirectory
        ),
        "{error}"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn the_added_environment_reaches_the_child() {
    let mut program = shell(r#"printf '%s' "$JARVIS_TEST_KEY""#);
    program
        .env
        .push((OsString::from("JARVIS_TEST_KEY"), OsString::from("k3y")));
    let mut child = Child::spawn(program, Pipes::Stdio).await.unwrap();
    let mut stdout = child.take_stdout().unwrap();
    let mut text = String::new();
    stdout.read_to_string(&mut text).await.unwrap();
    assert_eq!(text, "k3y");
    child.wait().await;
}

#[cfg(unix)]
#[tokio::test]
async fn the_environment_jarvis_gave_stays_too() {
    let program = shell(r#"printf '%s' "${PATH:+set}""#);
    let mut child = Child::spawn(program, Pipes::Stdio).await.unwrap();
    let mut stdout = child.take_stdout().unwrap();
    let mut text = String::new();
    stdout.read_to_string(&mut text).await.unwrap();
    assert_eq!(text, "set");
    child.wait().await;
}

#[cfg(unix)]
#[tokio::test]
async fn an_explicit_environment_inherits_nothing_else() {
    let mut program = Program::new("/bin/sh");
    program.args = vec![
        "-c".into(),
        r#"printf '%s|%s' "${HOME:+inherited}" "${JARVIS_TEST_KEY:-}""#.into(),
    ];
    program.environment = jarvis_process::Environment::Explicit;
    program
        .env
        .push((OsString::from("JARVIS_TEST_KEY"), OsString::from("k3y")));
    let mut child = Child::spawn(program, Pipes::Stdio).await.unwrap();
    let mut stdout = child.take_stdout().unwrap();
    let mut text = String::new();
    stdout.read_to_string(&mut text).await.unwrap();
    assert_eq!(text, "|k3y");
    child.wait().await;
}

#[cfg(unix)]
#[tokio::test]
async fn the_arguments_reach_the_child_in_order() {
    let mut program = shell(r#"printf '%s,' "$0" "$@""#);
    program.args.extend([
        OsString::from("one"),
        OsString::from("two"),
        OsString::from("three"),
    ]);
    let mut child = Child::spawn(program, Pipes::Stdio).await.unwrap();
    let mut stdout = child.take_stdout().unwrap();
    let mut text = String::new();
    stdout.read_to_string(&mut text).await.unwrap();
    assert_eq!(text, "one,two,three,");
    child.wait().await;
}

#[cfg(unix)]
#[tokio::test]
async fn a_drained_child_hands_out_no_pipe() {
    let mut child = Child::spawn(shell("exit 0"), Pipes::Drained).await.unwrap();
    assert!(child.take_stdin().is_none());
    assert!(child.take_stdout().is_none());
    child.wait().await;
}

#[cfg(unix)]
#[tokio::test]
async fn a_stdio_child_hands_out_each_pipe_once() {
    let mut child = Child::spawn(shell("read line"), Pipes::Stdio)
        .await
        .unwrap();
    let stdin = child.take_stdin().expect("the input is a pipe");
    assert!(child.take_stdin().is_none(), "the input is handed out once");
    assert!(
        child.take_stdout().is_some(),
        "the output is a pipe with `Stdio`"
    );
    assert!(
        child.take_stdout().is_none(),
        "the output is handed out once"
    );
    drop(stdin);
    child.kill().await.unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn a_child_reads_what_is_written_to_its_input() {
    let mut child = Child::spawn(shell(r#"read line; printf '%s' "$line""#), Pipes::Stdio)
        .await
        .unwrap();
    let mut stdin = child.take_stdin().unwrap();
    let mut stdout = child.take_stdout().unwrap();
    stdin.write_all(b"bonjour\n").await.unwrap();
    stdin.shutdown().await.unwrap();
    let mut text = String::new();
    stdout.read_to_string(&mut text).await.unwrap();
    assert_eq!(text, "bonjour");
    child.wait().await;
}

#[cfg(unix)]
#[tokio::test]
async fn a_drained_child_still_runs_to_its_exit() {
    // Its output goes nowhere: a child writing a lot to it must not block.
    let program = shell("head -c 200000 /dev/zero | tr '\\0' x; exit 4");
    let mut child = Child::spawn(program, Pipes::Drained).await.unwrap();
    let exit = tokio::time::timeout(std::time::Duration::from_secs(10), child.wait())
        .await
        .expect("the child is not blocked on its output");
    assert!(exit.status.contains("exit status: 4"), "{}", exit.status);
}

#[cfg(unix)]
#[tokio::test]
async fn debug_shows_the_process_id() {
    let child = Child::spawn(shell("sleep 30"), Pipes::Drained)
        .await
        .unwrap();
    let shown = format!("{child:?}");
    assert!(shown.contains("pid: Some("), "{shown}");
    drop(child);
}

#[cfg(unix)]
#[tokio::test]
async fn two_children_of_one_program_have_their_own_pipes() {
    let mut first = Child::spawn(shell(r"printf '%s' first"), Pipes::Stdio)
        .await
        .unwrap();
    let mut second = Child::spawn(shell(r"printf '%s' second"), Pipes::Stdio)
        .await
        .unwrap();
    let mut first_out = first.take_stdout().unwrap();
    let mut second_out = second.take_stdout().unwrap();
    let mut first_text = String::new();
    let mut second_text = String::new();
    first_out.read_to_string(&mut first_text).await.unwrap();
    second_out.read_to_string(&mut second_text).await.unwrap();
    assert_eq!(first_text, "first");
    assert_eq!(second_text, "second");
    first.wait().await;
    second.wait().await;
}

// A program's arguments are `OsString`s: one that is not valid Unicode still
// reaches the child unchanged where the system keeps bytes (`Unix`).
#[cfg(unix)]
#[tokio::test]
async fn an_argument_that_is_not_unicode_reaches_the_child() {
    use std::os::unix::ffi::OsStringExt as _;

    let mut program = shell(r#"printf '%s' "$0""#);
    program
        .args
        .push(OsString::from_vec(vec![b'a', 0xFF, b'b']));
    let mut child = Child::spawn(program, Pipes::Stdio).await.unwrap();
    let mut stdout = child.take_stdout().unwrap();
    let mut bytes = Vec::new();
    stdout.read_to_end(&mut bytes).await.unwrap();
    assert_eq!(bytes, vec![b'a', 0xFF, b'b']);
    child.wait().await;
}

// A start that failed leaves the starter able to start the next child.
#[cfg(unix)]
#[tokio::test]
async fn a_failed_start_does_not_break_the_next_one() {
    assert!(
        Child::spawn(Program::new(MISSING), Pipes::Drained)
            .await
            .is_err()
    );
    let mut child = Child::spawn(shell("exit 5"), Pipes::Drained).await.unwrap();
    let exit = child.wait().await;
    assert!(exit.status.contains("exit status: 5"), "{}", exit.status);
}

// `shell_with` is exercised through the pid helpers of the other tests; this
// keeps the support compiled here and proves the script's `$0`.
#[cfg(unix)]
#[tokio::test]
async fn the_script_receives_its_first_argument_as_zero() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("name");
    let script = r#"printf '%s' "$0" > "$1""#;
    let mut child = Child::spawn(shell_with(script, &[&file, &file]), Pipes::Drained)
        .await
        .unwrap();
    // `$0` is the first argument after the script, here the file itself.
    let exit = child.wait().await;
    assert!(exit.status.contains("exit status: 0"), "{}", exit.status);
    assert_eq!(
        tokio::fs::read_to_string(&file).await.unwrap(),
        file.display().to_string()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn the_standard_input_of_a_child_is_closed_when_it_is_dropped() {
    let mut child = Child::spawn(shell("read line"), Pipes::Stdio)
        .await
        .unwrap();
    let stdin = child.take_stdin().expect("the input is a pipe");
    // Its input is still open: the child waits for a line.
    let waiting = tokio::time::timeout(Duration::from_millis(300), child.wait()).await;
    assert!(
        waiting.is_err(),
        "the child did not wait for its input: {waiting:?}"
    );
    drop(stdin);
    let exit = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("the child reads the end of its input");
    assert!(exit.status.contains("exit status: 1"), "{}", exit.status);
}
