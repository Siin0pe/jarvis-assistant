//! Starting the `llama-server` process, behind a trait so the supervision can
//! be tested without llama-server or a GPU.

use std::fmt;
use std::io;
use std::process::Stdio;

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::task::JoinHandle;

use crate::launch::{API_KEY_ENV, LaunchSpec};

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

/// A running server process.
#[async_trait]
pub trait ServerProcess: Send + fmt::Debug {
    /// Waits until the process exits and says how it ended, for the logs and
    /// the `down` reason. Cancel safe: it can be raced in `select!`.
    async fn wait(&mut self) -> String;
    /// Kills the process and waits until it has exited.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] when the process cannot be killed.
    async fn kill(&mut self) -> io::Result<()>;
}

/// Starts the real `llama-server` as a child process.
///
/// On Windows the child gets no console window and joins a job object that
/// kills it when Jarvis exits, even when Jarvis is killed or crashes:
/// `kill_on_drop` only covers a clean drop. Dropping the launcher closes the
/// job, so it kills every process it started.
#[derive(Debug, Default)]
pub struct SystemLauncher {
    #[cfg(windows)]
    job: windows::LazyJob,
}

#[async_trait]
impl Launcher for SystemLauncher {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let mut command = Command::new(&spec.program);
        command
            .args(&spec.args)
            .env(API_KEY_ENV, &spec.api_key)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(windows::CREATE_NO_WINDOW);

        let mut child = command.spawn()?;
        #[cfg(windows)]
        if let Err(err) = self.job.assign(&child) {
            // Never leave a process that would survive Jarvis.
            if let Err(kill_err) = child.kill().await {
                tracing::warn!(error = %kill_err, "cannot kill llama-server outside its job");
            }
            return Err(err);
        }

        if let Some(stdout) = child.stdout.take() {
            tokio::spawn(drain(stdout));
        }
        let stderr = child
            .stderr
            .take()
            .map(|stderr| tokio::spawn(drain(stderr)));
        Ok(Box::new(SystemProcess { child, stderr }))
    }
}

/// Reads an output of the server until it closes, so the pipe never fills up
/// and blocks llama-server, and returns its last non-empty line. The lines are
/// not logged: until the S1 spike (JAR-41) shows llama-server never prints
/// prompts, its output may hold user content. Only the last error line is
/// kept, as the crash reason.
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
    child: Child,
    /// Reads the error output; its result is the last error line.
    stderr: Option<JoinHandle<Option<String>>>,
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
    async fn wait(&mut self) -> String {
        // `Child::wait` is cancel safe (tokio docs).
        let status = match self.child.wait().await {
            Ok(status) => status.to_string(),
            Err(err) => format!("wait failed: {err}"),
        };
        // The error output closes when the process exits: waiting for its
        // reader gives the last line without a race. llama-server starts no
        // child process that could keep it open.
        let last = match self.stderr.take() {
            Some(reader) => match reader.await {
                Ok(line) => line,
                Err(err) => {
                    tracing::warn!(error = %err, "llama-server output reader failed");
                    None
                }
            },
            None => None,
        };
        match last {
            Some(line) => format!("{status} ({line})"),
            None => status,
        }
    }

    async fn kill(&mut self) -> io::Result<()> {
        self.child.kill().await
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::Duration;

    /// `cmd /C` with one word per argument: a single argument with spaces
    /// gets quoted in a way `cmd` does not read as intended.
    fn spec(words: &[&str]) -> LaunchSpec {
        LaunchSpec {
            program: "cmd".into(),
            args: std::iter::once("/C")
                .chain(words.iter().copied())
                .map(Into::into)
                .collect(),
            port: 0,
            base_url: String::new(),
            api_key: "k3y".into(),
        }
    }

    #[allow(clippy::unwrap_used, reason = "test helper")]
    async fn run(words: &[&str]) -> String {
        // Kept alive: dropping the launcher closes its job, which kills the process.
        let launcher = SystemLauncher::default();
        let mut process = launcher.launch(&spec(words)).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), process.wait())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn reports_the_exit_code() {
        let how = run(&["exit", "3"]).await;
        assert!(how.contains("exit code: 3"), "{how}");
    }

    #[tokio::test]
    async fn passes_the_key_and_keeps_the_last_error_line() {
        let how = run(&["echo", "key=%LLAMA_API_KEY%", "1>&2"]).await;
        assert!(how.contains("key=k3y"), "{how}");
    }

    #[tokio::test]
    async fn kill_stops_the_process() {
        let launcher = SystemLauncher::default();
        let mut process = launcher
            .launch(&spec(&["ping", "-n", "30", "127.0.0.1"]))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), process.kill())
            .await
            .unwrap()
            .unwrap();
    }
}
