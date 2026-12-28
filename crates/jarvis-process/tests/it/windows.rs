//! Contract tests of the Windows job: `Child::wait` and `Child::output`
//! return when the program exits, and kill what it left running.

#![cfg(windows)]

use std::time::Duration;

use jarvis_process::{Child, Pipes, Program};
use tokio::io::AsyncReadExt as _;

/// Far under the 29 s the process left behind runs, far over the 2 s of the
/// program.
const LIMIT: Duration = Duration::from_secs(10);

/// A `cmd` that leaves a `ping` of about 29 s behind, on its outputs, and
/// exits about 2 s later, once that `ping` has written.
fn leaving_a_ping_behind() -> Program {
    let mut program = Program::new("cmd");
    // One word per argument: `cmd` misreads a quoted one.
    program.args = "/c start /b ping -n 30 127.0.0.1 & ping -n 3 127.0.0.1 >nul"
        .split(' ')
        .map(Into::into)
        .collect();
    program
}

#[tokio::test]
async fn a_wait_returns_with_the_program_and_kills_what_it_left() {
    let mut child = Child::spawn(leaving_a_ping_behind(), Pipes::Stdio)
        .await
        .unwrap();
    let mut stdout = child.take_stdout().unwrap();

    let exit = tokio::time::timeout(LIMIT, child.wait())
        .await
        .expect("the wait does not wait for the whole job");
    assert!(exit.status.ends_with(": 0"), "{}", exit.status);

    // The pipe closes only once the `ping` is dead. A process killed with its
    // job exits with code 0: the time is the proof.
    let mut written = Vec::new();
    tokio::time::timeout(LIMIT, stdout.read_to_end(&mut written))
        .await
        .expect("the process left behind is killed")
        .unwrap();
    let written = String::from_utf8_lossy(&written);
    assert!(written.contains("127.0.0.1"), "no process was left behind");
}

#[tokio::test]
async fn a_process_left_behind_does_not_block_a_run() {
    let output = tokio::time::timeout(LIMIT, Child::output(leaving_a_ping_behind(), 4_096))
        .await
        .expect("the run ends with its program")
        .unwrap();
    assert!(output.status.success());
    assert!(
        output.stdout.contains("127.0.0.1"),
        "no process was left behind"
    );
}
