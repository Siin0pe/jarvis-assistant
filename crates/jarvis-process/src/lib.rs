//! Child processes that die with Jarvis: `llama-server` (ADR-0013) and the
//! plugins' MCP servers (ADR-0004).
//!
//! [`Child::spawn`] starts a program with `process-wrap`. Dropping the
//! [`Child`], or [`Child::kill`], kills it and every process it started. When
//! the program exits on its own, what it started is killed too, as soon as
//! [`Child::wait`] sees it exit. What happens when Jarvis dies differs by
//! system:
//!
//! - Windows: the process gets no console window and runs in its own job
//!   object, which kills it and every process it started when Jarvis exits,
//!   even when Jarvis is killed or crashes.
//! - Linux: the process leads its own process group, which dropping or
//!   killing the handle kills. When Jarvis dies, even killed or crashed, the
//!   kernel kills the process (`PR_SET_PDEATHSIG`); a process it started
//!   would survive. The process is started from a thread that lives as long
//!   as Jarvis, as the kernel ties the signal to the starting thread.
//! - macOS: the process leads its own process group, which dropping or
//!   killing the handle kills. The system has no way to kill a child when
//!   its parent dies: after a Jarvis that is killed or crashes, the process
//!   keeps running until it is killed by hand. Being in its own group, it
//!   does not get a Ctrl+C typed in the terminal that started Jarvis either.
//!
//! The error output is always read, so the pipe never fills up and blocks
//! the process, and its last line is kept apart from the exit status: it may
//! hold user content, so it is never logged ([`ProcessExit`]).
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> std::io::Result<()> {
//! use jarvis_process::{Child, Pipes, Program};
//!
//! let mut child = Child::spawn(Program::new("llama-server"), Pipes::Drained).await?;
//! let exit = child.wait().await;
//! println!("{}", exit.status);
//! # Ok(())
//! # }
//! ```

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};

use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::task::JoinHandle;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

/// The program to start, with its arguments and environment.
///
/// Its [`Debug`](fmt::Debug) output hides the environment's values, which
/// may hold a key or a plugin's secret setting.
#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    /// The executable.
    pub path: PathBuf,
    /// Its arguments.
    pub args: Vec<OsString>,
    /// Variables added to Jarvis's environment.
    pub env: Vec<(OsString, OsString)>,
}

impl Program {
    /// `path` with no argument and no added variable.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.env.iter().map(|(name, _value)| name).collect();
        f.debug_struct("Program")
            .field("path", &self.path)
            .field("args", &self.args)
            .field("env", &names)
            .finish()
    }
}

/// What becomes of the standard input and output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pipes {
    /// No input; the output is read and thrown away, never logged
    /// (`llama-server`, ADR-0013).
    Drained,
    /// Both are pipes the caller takes, with [`Child::take_stdin`] and
    /// [`Child::take_stdout`] (an MCP server on stdio).
    Stdio,
}

/// How a process ended.
///
/// Its [`Debug`](fmt::Debug) hides the error line, so logging the whole value
/// cannot leak it.
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessExit {
    /// The exit status, such as `exit code: 3`: safe to log.
    pub status: String,
    /// The last non-empty line of the error output, if any. It may hold user
    /// content (ADR-0013): it may be shown to the user, never logged.
    pub last_error_line: Option<String>,
}

impl fmt::Debug for ProcessExit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessExit")
            .field("status", &self.status)
            .field(
                "last_error_line",
                &self.last_error_line.as_ref().map(|_| "<hidden>"),
            )
            .finish()
    }
}

/// A running child process.
pub struct Child {
    process: Box<dyn ChildWrapper>,
    /// Reads the error output until it closes; cleared once it has.
    stderr: Option<JoinHandle<Option<String>>>,
    /// The error output's last line, once it closed.
    last_error_line: Option<String>,
    /// Whether the rest of the group was killed after the leader was reaped:
    /// only once, as the group id may be reused later.
    #[cfg(unix)]
    group_killed: bool,
}

impl Child {
    /// Starts `program`. It does not wait for the program to be ready.
    ///
    /// Cancel safe: a start the caller stops waiting for is killed.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…).
    #[cfg_attr(
        not(target_os = "linux"),
        expect(
            clippy::unused_async,
            clippy::unused_async_trait_impl,
            reason = "only Linux awaits, its starter thread; the API stays one on every system"
        )
    )]
    pub async fn spawn(program: Program, pipes: Pipes) -> io::Result<Self> {
        let mut command = CommandWrap::with_new(&program.path, |command| {
            command
                .args(&program.args)
                .envs(program.env.iter().map(|(name, value)| (name, value)))
                .stdin(match pipes {
                    Pipes::Drained => Stdio::null(),
                    Pipes::Stdio => Stdio::piped(),
                })
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        });
        command.wrap(KillOnDrop);
        #[cfg(windows)]
        windows::wrap(&mut command);
        #[cfg(unix)]
        unix::wrap(&mut command);
        #[cfg(target_os = "linux")]
        linux::wrap(&mut command)?;

        // On Windows, `process-wrap` kills a process it could not put in its
        // job, so a failed start leaves none behind.
        #[cfg(target_os = "linux")]
        let mut child = linux::spawn(command).await?;
        #[cfg(not(target_os = "linux"))]
        let mut child = command.spawn()?;
        if pipes == Pipes::Drained
            && let Some(stdout) = child.stdout().take()
        {
            tokio::spawn(drain(stdout));
        }
        let stderr = child
            .stderr()
            .take()
            .map(|stderr| tokio::spawn(drain(stderr)));
        Ok(Self {
            process: child,
            stderr,
            last_error_line: None,
            #[cfg(unix)]
            group_killed: false,
        })
    }

    /// The process's id, until it is reaped.
    #[must_use]
    pub fn id(&self) -> Option<u32> {
        self.process.id()
    }

    /// The standard input, once, with [`Pipes::Stdio`].
    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.process.stdin().take()
    }

    /// The standard output, once, with [`Pipes::Stdio`].
    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.process.stdout().take()
    }

    /// Waits until the process exits and says how it ended: its status for
    /// the logs, its last error line for the user only.
    ///
    /// Cancel safe: it can be raced in `select!`. If a cancelled wait reaped
    /// the process, the group is killed by the next call.
    pub async fn wait(&mut self) -> ProcessExit {
        let status = match self.reap().await {
            Ok(status) => status.to_string(),
            Err(err) => format!("wait failed: {err}"),
        };
        // The error output closes when the process exits: waiting for its
        // reader gives the last line without a race. A process it started
        // could keep it open: `reap` killed it.
        // The reader stays in `self` until it is done: a wait dropped
        // while it reads loses nothing, the next one goes on.
        if let Some(reader) = self.stderr.as_mut() {
            let read = reader.await;
            self.stderr = None;
            self.last_error_line = read.unwrap_or_else(|err| {
                tracing::warn!(error = %err, "child output reader failed");
                None
            });
        }
        let last_error_line = self.last_error_line.clone();
        ProcessExit {
            status,
            last_error_line,
        }
    }

    /// Kills the process and every process it started, and waits until it
    /// has exited. A process that already exited is not an error.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when the process cannot be killed.
    pub async fn kill(&mut self) -> io::Result<()> {
        // A group already ending is not an error: it is still waited for.
        #[cfg(unix)]
        unix::kill_group(self.process.as_mut())?;
        #[cfg(not(unix))]
        self.process.start_kill()?;
        self.reap().await.map(drop)
    }

    /// Waits until the process exits. On Unix, then kills what is left of
    /// its group, once, before anything else can await.
    ///
    /// Cancel safe, as the child's wait: tokio's `Child::wait` is, and
    /// `process-wrap`'s job wait lets go of the job when dropped.
    async fn reap(&mut self) -> io::Result<ExitStatus> {
        let status = self.process.wait().await;
        #[cfg(unix)]
        if !self.group_killed {
            self.group_killed = true;
            if let Err(err) = unix::kill_group_after_exit(self.process.as_mut()) {
                tracing::warn!(error = %err, "could not kill what the child started");
            }
        }
        status
    }
}

/// Reads an output of the process until it closes, so the pipe never fills
/// up and blocks the process, and returns its last non-empty line. No line is
/// logged: the output may hold user content.
async fn drain(output: impl AsyncRead + Unpin) -> Option<String> {
    let mut lines = BufReader::new(output).lines();
    let mut last = None;
    while let Ok(Some(line)) = lines.next_line().await {
        if !line.trim().is_empty() {
            last = Some(line);
        }
    }
    last
}

impl fmt::Debug for Child {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Child")
            .field("pid", &self.process.id())
            .finish_non_exhaustive()
    }
}

#[cfg(unix)]
impl Drop for Child {
    /// tokio's `kill_on_drop` only kills the process: kill its whole group.
    fn drop(&mut self) {
        if let Err(err) = unix::kill_group(self.process.as_mut()) {
            tracing::debug!(error = %err, "child group already gone");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_the_environment_values() {
        let mut program = Program::new("server");
        program.env.push(("KEY".into(), "secret".into()));
        let shown = format!("{program:?}");
        assert!(shown.contains("KEY"), "{shown}");
        assert!(!shown.contains("secret"), "{shown}");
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
}
