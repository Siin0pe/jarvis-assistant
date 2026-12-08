//! Helpers shared by the child-process contract tests: a shell command, the
//! process id a child writes to a file, and whether that process still runs.

#![cfg(unix)]
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code, each test binary uses part of it"
)]

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use jarvis_process::Program;

/// `sh -c script`, with `args` after the script: inside it, `$0` is the
/// first of `args`.
#[cfg(unix)]
pub(crate) fn shell_with(script: &str, args: &[&Path]) -> Program {
    let mut program = Program::new("sh");
    program.args = [std::ffi::OsString::from("-c"), script.into()]
        .into_iter()
        .chain(args.iter().map(|arg| arg.as_os_str().to_owned()))
        .collect();
    program
}

/// `sh -c script`, with no argument after the script.
#[cfg(unix)]
pub(crate) fn shell(script: &str) -> Program {
    shell_with(script, &[])
}

/// Writes the id of a process to the file `$0` in one rename, so a reader
/// never sees half of it.
#[cfg(unix)]
pub(crate) const WRITE_PID: &str = r#"echo "$PID" > "$0.tmp" && mv "$0.tmp" "$0""#;

/// Reads the process id the script wrote to `file`, for 10 s at most.
#[cfg(unix)]
pub(crate) async fn read_pid(file: &Path) -> u32 {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::time::Instant::now() < deadline {
        if let Ok(text) = tokio::fs::read_to_string(file).await
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no process id in {}", file.display());
}

/// Polls until the file exists, for 10 s at most.
#[cfg(unix)]
pub(crate) async fn until_exists(file: &Path) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::time::Instant::now() < deadline {
        if tokio::fs::metadata(file).await.is_ok() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

/// Kills the process when dropped, so a failed test leaves none behind.
#[cfg(unix)]
pub(crate) struct Reaper(pub(crate) u32);

#[cfg(unix)]
impl Drop for Reaper {
    fn drop(&mut self) {
        let killed = std::process::Command::new("kill")
            .args(["-9", &self.0.to_string()])
            .stderr(Stdio::null())
            .status();
        if let Err(err) = killed {
            tracing::warn!(error = %err, "could not run kill");
        }
    }
}

/// Whether a process with this id exists (`kill -0` sends no signal).
#[cfg(unix)]
pub(crate) async fn alive(pid: u32) -> bool {
    tokio::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .is_ok_and(|status| status.success())
}

/// Polls until the process is gone, for 10 s at most.
#[cfg(unix)]
pub(crate) async fn until_gone(pid: u32) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::time::Instant::now() < deadline {
        if !alive(pid).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    false
}
