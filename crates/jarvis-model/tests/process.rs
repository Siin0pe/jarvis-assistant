//! The real process launcher against `cmd` (Windows) and `sh` (Unix): exit
//! codes, the key, the last error line, and the kill guarantees.

use std::time::Duration;

use jarvis_model::{LaunchSpec, Launcher, ProcessExit, SystemLauncher};

#[cfg(windows)]
mod windows {
    use super::{Duration, LaunchSpec, Launcher, ProcessExit, SystemLauncher};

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

    #[expect(clippy::unwrap_used, reason = "test helper")]
    async fn run(words: &[&str]) -> ProcessExit {
        let mut process = SystemLauncher.launch(&spec(words)).await.unwrap();
        tokio::time::timeout(Duration::from_secs(10), process.wait())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn reports_the_exit_code() {
        let how = run(&["exit", "3"]).await;
        assert!(how.status.contains("exit code: 3"), "{how:?}");
    }

    #[tokio::test]
    async fn passes_the_key_and_keeps_the_last_error_line_apart() {
        let how = run(&["echo", "key=%LLAMA_API_KEY%", "1>&2"]).await;
        assert_eq!(
            how.last_error_line.as_deref().map(str::trim),
            Some("key=k3y")
        );
        assert!(!how.status.contains("k3y"), "{how:?}");
        assert!(!format!("{how:?}").contains("k3y"), "{how:?}");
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

    /// How many `ping` processes have `marker` among their arguments, `None`
    /// when the processes cannot be read.
    ///
    /// Reads the process list in this process (`sysinfo`): a PowerShell
    /// started per check took up to 4 s under load, of a 10 s window.
    fn pings(marker: &str) -> Option<usize> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

        let mut system = System::new().ok()?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
        );
        let count = system
            .processes()
            .values()
            .filter(|process| process.name().eq_ignore_ascii_case("PING.EXE"))
            .filter(|process| {
                process
                    .cmd()
                    .iter()
                    .any(|arg| arg.to_string_lossy() == marker)
            })
            .count();
        Some(count)
    }

    /// Polls `pings(marker)` until it is `count`, for 10 s at most.
    async fn until_pings(marker: &str, count: usize) -> bool {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            if pings(marker) == Some(count) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        false
    }

    #[tokio::test]
    async fn dropping_the_process_kills_its_whole_tree() {
        // `cmd` starts `ping`: `kill_on_drop` alone kills `cmd`, only the job
        // kills `ping` too. The `-w` value marks this test's `ping`: the
        // whole process id, as Windows ids are multiples of 4 and a modulo
        // gave two runs at once the same marker.
        let marker = (40_000 + std::process::id()).to_string();
        let words = ["ping", "-n", "30", "-w", &marker, "127.0.0.1"];
        let process = SystemLauncher.launch(&spec(&words)).await.unwrap();
        assert!(until_pings(&marker, 1).await, "ping did not start");

        drop(process);
        // `ping -n 30` runs about 30 s: gone within 10 s means it was killed.
        assert!(until_pings(&marker, 0).await, "ping outlived its job");
    }
}

#[cfg(unix)]
mod unix {
    use super::{Duration, LaunchSpec, Launcher, ProcessExit, SystemLauncher};
    use std::ffi::OsString;
    use std::path::Path;
    use std::process::Stdio;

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

    #[expect(clippy::unwrap_used, reason = "test helper")]
    async fn run(script: &str) -> ProcessExit {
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
    #[expect(clippy::unwrap_used, reason = "test helper")]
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
    #[expect(clippy::unwrap_used, reason = "test helper")]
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
        assert!(how.status.contains("exit status: 3"), "{how:?}");
    }

    #[tokio::test]
    async fn passes_the_key_and_keeps_the_last_error_line_apart() {
        let how = run(r#"echo "key=$LLAMA_API_KEY" >&2"#).await;
        assert_eq!(how.last_error_line.as_deref(), Some("key=k3y"));
        assert!(!how.status.contains("k3y"), "{how:?}");
        assert!(!format!("{how:?}").contains("k3y"), "{how:?}");
    }

    #[tokio::test]
    async fn kill_stops_the_process() {
        let mut process = SystemLauncher.launch(&spec("sleep 30", &[])).await.unwrap();
        // `sleep 30` runs 30 s: stopped within 10 s means it was killed.
        tokio::time::timeout(Duration::from_secs(10), process.kill())
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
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

    #[tokio::test]
    async fn wait_kills_what_the_server_left_behind() {
        // `sh` starts `sleep` and exits: the group outlives its leader, and
        // `sleep` keeps the error output open, so `wait` would also hang.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pid");
        let script = format!("sleep 30 & PID=$!; {WRITE_PID}; exit 0");
        let mut process = SystemLauncher
            .launch(&spec(&script, &[&file]))
            .await
            .unwrap();
        let sleep = read_pid(&file).await;
        let _reaper = Reaper(sleep);

        let how = tokio::time::timeout(Duration::from_secs(10), process.wait())
            .await
            .unwrap();
        assert!(how.status.contains("exit status: 0"), "{how:?}");
        // `sleep 30` runs 30 s: gone within 10 s means it was killed.
        assert!(until_gone(sleep).await, "sleep outlived llama-server");
    }

    #[tokio::test]
    async fn lists_the_devices_with_the_log_and_the_order_of_the_cards() {
        let program = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/list_devices.sh");
        let listing = SystemLauncher
            .list_devices(Path::new(program))
            .await
            .unwrap();
        assert_eq!(listing.stdout.trim(), "Available devices:");
        assert_eq!(listing.stderr.trim(), "order: PCI_BUS_ID");
        // The server numbers the cards the same way.
        let how = run(r#"echo "order: $CUDA_DEVICE_ORDER" >&2"#).await;
        assert_eq!(how.last_error_line.as_deref(), Some("order: PCI_BUS_ID"));
    }

    #[tokio::test]
    async fn a_listing_that_fails_is_an_error() {
        assert!(
            SystemLauncher
                .list_devices(Path::new("false"))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn kill_after_the_server_exited_succeeds() {
        let mut process = SystemLauncher.launch(&spec("exit 0", &[])).await.unwrap();
        // Nothing waits for it: the leader stays a zombie, the only member of
        // its group, which macOS refuses to signal (`EPERM`).
        tokio::time::sleep(Duration::from_millis(500)).await;

        tokio::time::timeout(Duration::from_secs(10), process.kill())
            .await
            .unwrap()
            .unwrap();
        // The kill waited for the process: `wait` returns at once.
        let how = tokio::time::timeout(Duration::from_secs(1), process.wait())
            .await
            .unwrap();
        assert!(how.status.contains("exit status: 0"), "{how:?}");
    }

    /// Where `jarvis_to_kill` writes the id of the server it starts.
    #[cfg(target_os = "linux")]
    const PID_FILE_ENV: &str = "JARVIS_TEST_SERVER_PID_FILE";

    /// Not a test: `dies_with_jarvis` runs it in a process of its own and
    /// kills it. Ignored so it is out of the test list; the child asks for
    /// it with `--ignored`.
    #[cfg(target_os = "linux")]
    #[ignore = "a helper run by dies_with_jarvis, not a test"]
    #[tokio::test]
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
    async fn dies_with_jarvis() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pid");
        // This test binary, running only the ignored `jarvis_to_kill`.
        let mut jarvis = tokio::process::Command::new(std::env::current_exe().unwrap())
            .args(["unix::jarvis_to_kill", "--exact", "--ignored"])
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
