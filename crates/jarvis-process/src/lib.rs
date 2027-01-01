//! Child processes that die with Jarvis: `llama-server` (ADR-0242) and the
//! plugins' MCP servers (ADR-0237).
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
//! hold user content, so this crate never logs it ([`ProcessExit`]). A
//! caller that knows which lines are safe gets each one through
//! [`Child::spawn_reporting`] and logs those.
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

mod system;

mod output;
mod program;

pub use output::LineReport;
use output::{ErrorOutput, drain, read_start};
pub use program::{Environment, Pipes, Program};
use system::{Current, Group as _, System};

/// What a program that ran to its end wrote ([`Child::output`]). It may hold
/// user content: the caller decides what it logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// How the program ended.
    pub status: ExitStatus,
    /// The start of its standard output.
    pub stdout: String,
    /// The start of its error output.
    pub stderr: String,
}

/// A running child process.
pub struct Child {
    process: Box<dyn ChildWrapper>,
    /// The error output, read until it closes.
    stderr: ErrorOutput,
    /// What is left to kill once the leader is reaped (on Unix, the rest of
    /// its group, once).
    group: <Current as System>::Group,
}

impl Child {
    /// Starts `program`. It does not wait for the program to be ready.
    ///
    /// Cancel safe: a start the caller stops waiting for is killed.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…).
    pub async fn spawn(program: Program, pipes: Pipes) -> io::Result<Self> {
        Self::start(program, pipes, None).await
    }

    /// Starts `program` as [`Child::spawn`] does, and gives each non-empty
    /// line of its error output to `report`, on the task that reads it.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…).
    pub async fn spawn_reporting(
        program: Program,
        pipes: Pipes,
        report: LineReport,
    ) -> io::Result<Self> {
        Self::start(program, pipes, Some(report)).await
    }

    /// Runs `program` to its end and returns the first `limit` bytes of each
    /// of its outputs; what comes past them is read and dropped. Its standard
    /// input is closed at once. What it started is killed when it exits, as
    /// [`Child::wait`] does, so an output it left open does not block.
    ///
    /// Cancel safe: a run the caller stops waiting for is killed.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…),
    /// or of an output that could not be read.
    pub async fn output(program: Program, limit: usize) -> io::Result<Output> {
        let mut child = Self::launch(program, Pipes::Stdio).await?;
        drop(child.take_stdin());
        let stdout = child.take_stdout();
        let stderr = child.process.stderr().take();
        // The exit is awaited while the outputs are read: a process the program
        // started holds them open until the exit kills it.
        let (status, stdout, stderr) = tokio::try_join!(
            child.reap(),
            async {
                match stdout {
                    Some(stdout) => read_start(stdout, limit).await,
                    None => Ok(String::new()),
                }
            },
            async {
                match stderr {
                    Some(stderr) => read_start(stderr, limit).await,
                    None => Ok(String::new()),
                }
            },
        )?;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }

    async fn start(program: Program, pipes: Pipes, report: Option<LineReport>) -> io::Result<Self> {
        let mut child = Self::launch(program, pipes).await?;
        if let Some(stderr) = child.process.stderr().take() {
            child.stderr = ErrorOutput::Reading(tokio::spawn(drain(stderr, report)));
        }
        Ok(child)
    }

    /// Starts `program`, its error output not read yet.
    async fn launch(program: Program, pipes: Pipes) -> io::Result<Self> {
        let mut command = CommandWrap::with_new(&program.path, |command| {
            if program.environment == Environment::Explicit {
                command.env_clear();
            }
            command
                .args(&program.args)
                .envs(program.env.iter().map(|(name, value)| (name, value)))
                .stdin(pipes.stdio())
                .stdout(pipes.stdio())
                .stderr(Stdio::piped());
        });
        command.wrap(KillOnDrop);
        Current::wrap(&mut command)?;
        Ok(Self {
            process: Current::spawn(command).await?,
            stderr: ErrorOutput::Read(None),
            group: <Current as System>::Group::new(),
        })
    }

    /// The process's id for the system, `None` once it has exited and was
    /// waited for.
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
        Current::kill(self.process.as_mut())?;
        self.reap().await.map(drop)
    }

    /// Waits until the process exits and what it started is killed: by the
    /// system's wait on Windows, and on Unix by killing what is left of its
    /// group, once, before anything else can await.
    ///
    /// Cancel safe: tokio's `Child::wait` is, and `process-wrap`'s job wait
    /// lets go of the job when dropped.
    async fn reap(&mut self) -> io::Result<ExitStatus> {
        let status = Current::wait(self.process.as_mut()).await;
        self.group.after_exit(self.process.as_mut());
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

impl Drop for Child {
    /// tokio's `kill_on_drop` only kills the process: on Unix, kill its whole
    /// group too (Windows closes the job, which kills every process in it).
    fn drop(&mut self) {
        Current::on_drop(self.process.as_mut());
    }
}

#[cfg(test)]
mod tests;
