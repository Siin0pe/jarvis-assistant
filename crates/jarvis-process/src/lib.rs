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

#![forbid(unsafe_code)]
use std::fmt;
use std::io;
use std::process::{ExitStatus, Stdio};

pub use jarvis_protocol::ProcessExit;
use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::process::{ChildStdin, ChildStdout};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

mod output;
mod program;

use output::{ErrorOutput, drain};
pub use program::{Pipes, Program};

/// A running child process.
pub struct Child {
    process: Box<dyn ChildWrapper>,
    /// The error output, read until it closes.
    stderr: ErrorOutput,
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
                .stdin(pipes.stdio())
                .stdout(pipes.stdio())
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
        let stderr = match child.stderr().take() {
            Some(stderr) => ErrorOutput::Reading(tokio::spawn(drain(stderr))),
            None => ErrorOutput::Read(None),
        };
        Ok(Self {
            process: child,
            stderr,
            #[cfg(unix)]
            group_killed: false,
        })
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
        // could keep it open: `reap` killed it. The reader stays in `self`
        // until it is done, so a wait dropped while it reads loses nothing.
        if let ErrorOutput::Reading(reader) = &mut self.stderr {
            let line = reader.await.unwrap_or_else(|err| {
                tracing::warn!(error = %err, "child output reader failed");
                None
            });
            self.stderr = ErrorOutput::Read(line);
        }
        let last_error_line = match &self.stderr {
            ErrorOutput::Read(line) => line.clone(),
            ErrorOutput::Reading(_) => None,
        };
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
mod tests;
