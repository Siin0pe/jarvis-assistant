//! Starting the `llama-server` process, behind a trait so the supervision can
//! be tested without llama-server or a GPU.

use std::fmt;
use std::io;
use std::process::{ExitStatus, Stdio};

use async_trait::async_trait;
use process_wrap::tokio::{ChildWrapper, CommandWrap, KillOnDrop};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::task::JoinHandle;

use crate::launch::{API_KEY_ENV, LaunchSpec};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

/// Starts the server process described by a [`LaunchSpec`].
#[async_trait]
pub trait Launcher: Send + Sync + fmt::Debug {
    /// Starts the process. It must not block until the model is loaded.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] of the failed start (missing program, no rights…).
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>>;
}

/// How a server process ended.
///
/// Its [`Debug`](fmt::Debug) hides the error line, so logging the whole value
/// cannot leak it.
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessExit {
    /// The exit status, such as `exit code: 3`: safe to log.
    pub status: String,
    /// The last non-empty line of the error output, if any. It may hold user
    /// content (ADR-0013): it goes to the `down` reason shown in the HUD,
    /// never to a log.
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

/// A running server process.
#[async_trait]
pub trait ServerProcess: Send + fmt::Debug {
    /// Waits until the process exits and says how it ended: its status for
    /// the logs, its last error line for the `down` reason only. Cancel safe:
    /// it can be raced in `select!`.
    async fn wait(&mut self) -> ProcessExit;
    /// Kills the process and waits until it has exited.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when the process cannot be killed.
    async fn kill(&mut self) -> io::Result<()>;
}

/// Starts the real `llama-server` as a child process, with `process-wrap`.
///
/// Dropping the process, or [`ServerProcess::kill`], kills it and every
/// process it started. When llama-server exits on its own, what it started is
/// killed too, as soon as [`ServerProcess::wait`] sees it exit. What happens
/// when Jarvis dies differs by system:
///
/// - Windows: the process gets no console window and runs in its own job
///   object, which kills it and every process it started when Jarvis exits,
///   even when Jarvis is killed or crashes.
/// - Linux: the process leads its own process group, which dropping or
///   killing the handle kills. When Jarvis dies, even killed or crashed, the
///   kernel kills llama-server (`PR_SET_PDEATHSIG`); a process it started
///   would survive, but llama-server starts none. The process is started
///   from a thread that lives as long as Jarvis, as the kernel ties the
///   signal to the starting thread.
/// - macOS: the process leads its own process group, which dropping or
///   killing the handle kills. The system has no way to kill a child when
///   its parent dies: after a Jarvis that is killed or crashes, llama-server
///   keeps running, and keeps its memory, until it is killed by hand. Being
///   in its own group, it does not get a Ctrl+C typed in the terminal that
///   started Jarvis either.
///
/// Linux and macOS have no equivalent of `CREATE_NO_WINDOW`: a program
/// started there opens no window.
#[derive(Debug, Default)]
pub struct SystemLauncher;

#[async_trait]
impl Launcher for SystemLauncher {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let mut command = CommandWrap::with_new(&spec.program, |command| {
            command
                .args(&spec.args)
                .env(API_KEY_ENV, &spec.api_key)
                .stdin(Stdio::null())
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
        if let Some(stdout) = child.stdout().take() {
            tokio::spawn(drain(stdout));
        }
        let stderr = child
            .stderr()
            .take()
            .map(|stderr| tokio::spawn(drain(stderr)));
        Ok(Box::new(SystemProcess {
            child,
            stderr,
            #[cfg(unix)]
            group_killed: false,
        }))
    }
}

/// Reads an output of the server until it closes, so the pipe never fills up
/// and blocks llama-server, and returns its last non-empty line. No line is
/// logged, the last error line included (ADR-0013): until the S1 spike
/// (JAR-41) shows llama-server never prints prompts, its output may hold user
/// content. The last error line is kept for the `down` reason shown in the
/// HUD, apart from the exit status that the logs get.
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

/// The real `llama-server` child process.
struct SystemProcess {
    child: Box<dyn ChildWrapper>,
    /// Reads the error output; its result is the last error line.
    stderr: Option<JoinHandle<Option<String>>>,
    /// Whether the rest of the group was killed after the leader was reaped:
    /// only once, as the group id may be reused later.
    #[cfg(unix)]
    group_killed: bool,
}

impl SystemProcess {
    /// Waits until llama-server exits. On Unix, then kills what is left of
    /// its group, once, before anything else can await.
    ///
    /// Cancel safe, as the child's wait. If a cancelled wait reaped the
    /// leader, the group is killed by the next call.
    async fn reap(&mut self) -> io::Result<ExitStatus> {
        let status = self.child.wait().await;
        #[cfg(unix)]
        if !self.group_killed {
            self.group_killed = true;
            if let Err(err) = unix::kill_group_after_exit(self.child.as_mut()) {
                tracing::warn!(error = %err, "could not kill what llama-server started");
            }
        }
        status
    }
}

impl fmt::Debug for SystemProcess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemProcess")
            .field("pid", &self.child.id())
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl ServerProcess for SystemProcess {
    async fn wait(&mut self) -> ProcessExit {
        // Cancel safe: tokio's `Child::wait` is, and `process-wrap`'s job
        // wait lets go of the job when dropped.
        let status = match self.reap().await {
            Ok(status) => status.to_string(),
            Err(err) => format!("wait failed: {err}"),
        };
        // The error output closes when the process exits: waiting for its
        // reader gives the last line without a race. A process llama-server
        // started could keep it open: `reap` killed it.
        let last_error_line = match self.stderr.take() {
            Some(reader) => match reader.await {
                Ok(line) => line,
                Err(err) => {
                    tracing::warn!(error = %err, "llama-server output reader failed");
                    None
                }
            },
            None => None,
        };
        ProcessExit {
            status,
            last_error_line,
        }
    }

    async fn kill(&mut self) -> io::Result<()> {
        // A group already ending is not an error: it is still waited for.
        #[cfg(unix)]
        unix::kill_group(self.child.as_mut())?;
        #[cfg(not(unix))]
        self.child.start_kill()?;
        self.reap().await.map(drop)
    }
}

#[cfg(unix)]
impl Drop for SystemProcess {
    /// tokio's `kill_on_drop` only kills llama-server: kill its whole group.
    fn drop(&mut self) {
        if let Err(err) = unix::kill_group(self.child.as_mut()) {
            tracing::debug!(error = %err, "llama-server group already gone");
        }
    }
}
