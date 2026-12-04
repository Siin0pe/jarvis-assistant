//! Starting the `llama-server` process, behind a trait so the supervision can
//! be tested without llama-server or a GPU.

use std::fmt;
use std::io;
use std::process::Stdio;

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

/// Starts the real `llama-server` as a child process, with `process-wrap`.
///
/// Dropping the process, or [`ServerProcess::kill`], kills it and every
/// process it started. What happens when Jarvis dies differs by system:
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
    child: Box<dyn ChildWrapper>,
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
        // Cancel safe: tokio's `Child::wait` is, and `process-wrap`'s job
        // wait lets go of the job when dropped.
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
        #[cfg(unix)]
        if self.child.id().is_none() {
            // Already reaped: its group id may belong to another group now.
            return Ok(());
        }
        Box::into_pin(self.child.kill()).await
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
        let mut process = SystemLauncher.launch(&spec(words)).await.unwrap();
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
        let mut process = SystemLauncher
            .launch(&spec(&["ping", "-n", "30", "127.0.0.1"]))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(10), process.kill())
            .await
            .unwrap()
            .unwrap();
    }

    /// How many `ping` processes run with `marker` in their command line.
    #[allow(clippy::unwrap_used, reason = "test helper")]
    async fn pings(marker: &str) -> usize {
        let query = format!(
            "@(Get-CimInstance Win32_Process -Filter \"Name = 'PING.EXE' and CommandLine like '%{marker}%'\").Count"
        );
        let output = tokio::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &query])
            .output()
            .await
            .unwrap();
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .unwrap()
    }

    /// Polls `pings(marker)` until it is `count`, for 10 s at most.
    async fn until_pings(marker: &str, count: usize) -> bool {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            if pings(marker).await == count {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        false
    }

    #[tokio::test]
    async fn dropping_the_process_kills_its_whole_tree() {
        // `cmd` starts `ping`: `kill_on_drop` alone kills `cmd`, only the job
        // kills `ping` too. The `-w` value marks this test's `ping`.
        let marker = format!("-w {}", 40_000 + std::process::id() % 10_000);
        let words: Vec<&str> = ["ping", "-n", "30"]
            .into_iter()
            .chain(marker.split(' '))
            .chain(["127.0.0.1"])
            .collect();
        let process = SystemLauncher.launch(&spec(&words)).await.unwrap();
        assert!(until_pings(&marker, 1).await, "ping did not start");

        drop(process);
        // `ping -n 30` runs about 30 s: gone within 10 s means it was killed.
        assert!(until_pings(&marker, 0).await, "ping outlived its job");
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::Path;
    use std::time::Duration;

    /// `sh -c script args…`: inside the script, `$0` is the first of `args`.
    fn spec(script: &str, args: &[&Path]) -> LaunchSpec {
        LaunchSpec {
            program: "sh".into(),
            args: [OsString::from("-c"), script.into()]
                .into_iter()
                .chain(args.iter().map(|arg| arg.as_os_str().to_owned()))
                .collect(),
            port: 0,
            base_url: String::new(),
            api_key: "k3y".into(),
        }
    }

    /// Writes the id of a process to the file `$0` in one rename, so a
    /// reader never sees half of it.
    const WRITE_PID: &str = r#"echo "$PID" > "$0.tmp" && mv "$0.tmp" "$0""#;

    #[allow(clippy::unwrap_used, reason = "test helper")]
    async fn run(script: &str) -> String {
        let mut process = SystemLauncher.launch(&spec(script, &[])).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), process.wait())
            .await
            .unwrap()
    }

    /// Kills the process when dropped, so a failed test leaves none behind.
    struct Reaper(u32);

    impl Drop for Reaper {
        fn drop(&mut self) {
            let killed = std::process::Command::new("kill")
                .args(["-9", &self.0.to_string()])
                .stderr(std::process::Stdio::null())
                .status();
            if let Err(err) = killed {
                tracing::warn!(error = %err, "could not run kill");
            }
        }
    }

    /// Whether a process with this id exists (`kill -0` sends no signal).
    #[allow(clippy::unwrap_used, reason = "test helper")]
    async fn alive(pid: u32) -> bool {
        tokio::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .await
            .unwrap()
            .success()
    }

    /// Polls until the process is gone, for 10 s at most.
    async fn until_gone(pid: u32) -> bool {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            if !alive(pid).await {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        false
    }

    /// Reads the process id the script writes to `file`, for 10 s at most.
    #[allow(clippy::unwrap_used, reason = "test helper")]
    async fn read_pid(file: &Path) -> u32 {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            if let Ok(text) = tokio::fs::read_to_string(file).await {
                return text.trim().parse().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no process id in {}", file.display());
    }

    #[tokio::test]
    async fn reports_the_exit_code() {
        let how = run("exit 3").await;
        assert!(how.contains("exit status: 3"), "{how}");
    }

    #[tokio::test]
    async fn passes_the_key_and_keeps_the_last_error_line() {
        let how = run(r#"echo "key=$LLAMA_API_KEY" >&2"#).await;
        assert!(how.contains("key=k3y"), "{how}");
    }

    #[tokio::test]
    #[allow(clippy::unwrap_used, reason = "test")]
    async fn kill_stops_the_process() {
        let mut process = SystemLauncher.launch(&spec("sleep 30", &[])).await.unwrap();
        // `sleep 30` runs 30 s: stopped within 10 s means it was killed.
        tokio::time::timeout(Duration::from_secs(10), process.kill())
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    #[allow(clippy::unwrap_used, reason = "test")]
    async fn dropping_the_process_kills_its_whole_tree() {
        // `sh` starts `sleep`: `kill_on_drop` alone kills `sh`, only killing
        // the group kills `sleep` too.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pid");
        let script = format!("sleep 30 & PID=$!; {WRITE_PID}; wait");
        let process = SystemLauncher
            .launch(&spec(&script, &[&file]))
            .await
            .unwrap();
        let sleep = read_pid(&file).await;
        let _reaper = Reaper(sleep);
        assert!(alive(sleep).await, "sleep did not start");

        drop(process);
        // `sleep 30` runs 30 s: gone within 10 s means it was killed.
        assert!(until_gone(sleep).await, "sleep outlived its group");
    }

    /// Where `jarvis_to_kill` writes the id of the server it starts.
    #[cfg(target_os = "linux")]
    const PID_FILE_ENV: &str = "JARVIS_TEST_SERVER_PID_FILE";

    /// Not a test on its own: the Jarvis that `dies_with_jarvis` runs in a
    /// process of its own and kills. Returns at once when run by `cargo test`.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[allow(clippy::unwrap_used, reason = "test")]
    async fn jarvis_to_kill() {
        let Some(file) = std::env::var_os(PID_FILE_ENV) else {
            return;
        };
        let script = format!("PID=$$; {WRITE_PID}; exec sleep 30");
        let _server = SystemLauncher
            .launch(&spec(&script, &[Path::new(&file)]))
            .await
            .unwrap();
        std::future::pending::<()>().await;
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[allow(clippy::unwrap_used, reason = "test")]
    async fn dies_with_jarvis() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pid");
        // This test binary, running only `jarvis_to_kill`.
        let mut jarvis = tokio::process::Command::new(std::env::current_exe().unwrap())
            .args(["process::unix_tests::jarvis_to_kill", "--exact"])
            .env(PID_FILE_ENV, &file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let server = read_pid(&file).await;
        let _reaper = Reaper(server);

        // `SIGKILL`: Jarvis drops nothing and kills nothing itself.
        jarvis.kill().await.unwrap();
        // `sleep 30` runs 30 s: gone within 10 s means it was killed.
        assert!(until_gone(server).await, "llama-server outlived Jarvis");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    #[allow(clippy::unwrap_used, reason = "test")]
    async fn outlives_the_thread_that_launched_it() {
        // The kernel ties the death signal to the starting thread: started
        // from this short-lived thread, the process would die with it.
        let runtime = tokio::runtime::Handle::current();
        let mut process = std::thread::spawn(move || {
            runtime.block_on(SystemLauncher.launch(&spec("sleep 30", &[])))
        })
        .join()
        .unwrap()
        .unwrap();

        let ended = tokio::time::timeout(Duration::from_secs(1), process.wait()).await;
        assert!(
            ended.is_err(),
            "the process died with its thread: {ended:?}"
        );
        process.kill().await.unwrap();
    }
}
