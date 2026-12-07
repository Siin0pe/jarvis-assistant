//! Background CPU load during a measure: `stress-ng --cpu N`, started before
//! the measure and stopped after it (JAR-42: the models must stay usable on
//! a loaded machine).

use std::ffi::OsStr;
use std::process::Stdio;
use std::time::Duration;

use process_wrap::std::{ChildWrapper, CommandWrap};
use serde::{Deserialize, Serialize};

/// The load a measure ran under, as the report gives it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum Load {
    /// No load started by the bench.
    Idle,
    /// `stress-ng --cpu <workers>`, at normal priority or below.
    StressNg {
        /// CPU workers, each a busy thread.
        cpu_workers: u32,
        /// First line of `stress-ng --version`.
        version: String,
        /// Its niceness (`nice -n`): 0 is the bench's own priority, 10 has
        /// it yield to the bench, as Jarvis's voice threads would run above
        /// other programs. Absent from the reports written before it.
        #[serde(default)]
        nice: u32,
    },
}

impl Load {
    /// Short name for a file name: `idle`, `cpu4`, `cpu4nice10`.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Idle => "idle".to_owned(),
            Self::StressNg {
                cpu_workers,
                nice: 0,
                ..
            } => format!("cpu{cpu_workers}"),
            Self::StressNg {
                cpu_workers, nice, ..
            } => format!("cpu{cpu_workers}nice{nice}"),
        }
    }

    /// What a report says of it.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Idle => "none started by the bench".to_owned(),
            Self::StressNg {
                cpu_workers,
                version,
                nice: 0,
            } => format!("`stress-ng --cpu {cpu_workers}` ({version})"),
            Self::StressNg {
                cpu_workers,
                version,
                nice,
            } => format!("`nice -n {nice} stress-ng --cpu {cpu_workers}` ({version})"),
        }
    }
}

/// Error of the background load.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The program cannot be started (`stress-ng` not installed?).
    #[error("cannot start {program}")]
    Start {
        /// The program.
        program: String,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The program ended before the measure.
    #[error("{program} ended before the end of the measure ({status})")]
    Ended {
        /// The program.
        program: String,
        /// How it ended.
        status: std::process::ExitStatus,
    },
    /// `stress-ng --version` failed or printed nothing.
    #[error("stress-ng --version gave no version ({0})")]
    Version(std::process::ExitStatus),
    /// The program could not be stopped.
    #[error("cannot stop {program}")]
    Stop {
        /// The program.
        program: String,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
}

/// A load running in the background, in its own process group (a job object
/// on Windows): stopping it kills its workers too.
///
/// Dropped without [`BackgroundLoad::stop`], it is killed all the same.
#[derive(Debug)]
pub struct BackgroundLoad {
    program: String,
    child: Option<Box<dyn ChildWrapper>>,
    load: Load,
}

/// Time for the workers to start and reach full load before a measure.
pub const WARM_UP: Duration = Duration::from_secs(1);

impl BackgroundLoad {
    /// Starts `stress-ng --cpu <workers>` and waits [`WARM_UP`].
    ///
    /// # Errors
    ///
    /// When `stress-ng` cannot be started or ends during the warm-up.
    pub fn stress_ng(workers: u32) -> Result<Self, LoadError> {
        Self::stress_ng_niced(workers, 0)
    }

    /// Starts `nice -n <nice> stress-ng --cpu <workers>` and waits
    /// [`WARM_UP`]: a load the bench's threads take precedence over.
    ///
    /// # Errors
    ///
    /// When `stress-ng` (or `nice`, which Windows does not have) cannot be
    /// started or ends during the warm-up.
    pub fn stress_ng_niced(workers: u32, nice: u32) -> Result<Self, LoadError> {
        let version = version()?;
        let (program, args) = stress_ng_command(workers, nice);
        let mut load = Self::spawn(
            OsStr::new(program),
            &args,
            Load::StressNg {
                cpu_workers: workers,
                version,
                nice,
            },
        )?;
        load.warm_up(WARM_UP)?;
        Ok(load)
    }

    fn spawn(program: &OsStr, args: &[String], load: Load) -> Result<Self, LoadError> {
        let name = program.to_string_lossy().into_owned();
        let mut command = CommandWrap::with_new(program, |command| {
            command
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
        });
        #[cfg(unix)]
        command.wrap(process_wrap::std::ProcessGroup::leader());
        #[cfg(windows)]
        command.wrap(process_wrap::std::JobObject);
        let child = command.spawn().map_err(|source| LoadError::Start {
            program: name.clone(),
            source,
        })?;
        Ok(Self {
            program: name,
            child: Some(child),
            load,
        })
    }

    /// Waits `time`, then checks the load still runs.
    fn warm_up(&mut self, time: Duration) -> Result<(), LoadError> {
        std::thread::sleep(time);
        self.still_running()
    }

    /// An error if the load has ended: a measure meant to run under it did
    /// not.
    fn still_running(&mut self) -> Result<(), LoadError> {
        let Some(child) = self.child.as_mut() else {
            return Ok(());
        };
        let status = child.try_wait().map_err(|source| LoadError::Stop {
            program: self.program.clone(),
            source,
        })?;
        match status {
            None => Ok(()),
            Some(status) => Err(LoadError::Ended {
                program: self.program.clone(),
                status,
            }),
        }
    }

    /// What the report says about this load.
    #[must_use]
    pub fn load(&self) -> &Load {
        &self.load
    }

    /// Checks the load ran until now, then kills it and its workers and
    /// waits for them.
    ///
    /// # Errors
    ///
    /// [`LoadError::Ended`] when the load ended during the measure (the
    /// measure did not run under it), or when the processes cannot be
    /// waited for.
    pub fn stop(mut self) -> Result<(), LoadError> {
        let running = self.still_running();
        self.kill()?;
        running
    }

    /// Kills the group, then waits for it even when the kill failed: macOS
    /// refuses (`EPERM`) to signal a group whose only member is a zombie,
    /// and a group already gone gives `ESRCH`.
    fn kill(&mut self) -> Result<(), LoadError> {
        let Some(mut child) = self.child.take() else {
            return Ok(());
        };
        if let Err(error) = child.start_kill() {
            tracing::debug!(%error, program = %self.program, "kill refused, waiting anyway");
        }
        child.wait().map(drop).map_err(|source| LoadError::Stop {
            program: self.program.clone(),
            source,
        })
    }
}

impl Drop for BackgroundLoad {
    fn drop(&mut self) {
        if let Err(error) = self.kill() {
            tracing::warn!(%error, "background load left running");
        }
    }
}

/// First line of `stress-ng --version`.
///
/// # Errors
///
/// When it cannot run, fails, or prints nothing: the report names the
/// load's version, never an empty one.
fn version() -> Result<String, LoadError> {
    let output = std::process::Command::new("stress-ng")
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|source| LoadError::Start {
            program: "stress-ng".into(),
            source,
        })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next().map_or("", str::trim);
    if !output.status.success() || line.is_empty() {
        return Err(LoadError::Version(output.status));
    }
    Ok(line.to_owned())
}

/// The program and arguments that start `stress-ng --cpu <workers>` at
/// `nice`.
fn stress_ng_command(workers: u32, nice: u32) -> (&'static str, Vec<String>) {
    let stress = [
        "--cpu".to_owned(),
        workers.to_string(),
        "--quiet".to_owned(),
    ];
    if nice == 0 {
        return ("stress-ng", stress.to_vec());
    }
    let mut args = vec!["-n".to_owned(), nice.to_string(), "stress-ng".to_owned()];
    args.extend(stress);
    ("nice", args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_descriptions() {
        let load = |nice| Load::StressNg {
            cpu_workers: 4,
            version: "stress-ng 0.15".to_owned(),
            nice,
        };
        assert_eq!(Load::Idle.label(), "idle");
        assert_eq!(load(0).label(), "cpu4");
        assert_eq!(load(10).label(), "cpu4nice10");
        assert_eq!(load(0).describe(), "`stress-ng --cpu 4` (stress-ng 0.15)");
        assert_eq!(
            load(10).describe(),
            "`nice -n 10 stress-ng --cpu 4` (stress-ng 0.15)"
        );
        // A report written before `nice` existed reads as nice 0.
        let old: Load =
            serde_json::from_str(r#"{"kind":"stressNg","cpuWorkers":4,"version":"v"}"#).unwrap();
        assert_eq!(old.label(), "cpu4");
    }

    #[test]
    fn a_niced_load_goes_through_nice() {
        assert_eq!(
            stress_ng_command(4, 0),
            (
                "stress-ng",
                vec!["--cpu".into(), "4".into(), "--quiet".into()]
            )
        );
        assert_eq!(
            stress_ng_command(4, 10),
            (
                "nice",
                vec![
                    "-n".into(),
                    "10".into(),
                    "stress-ng".into(),
                    "--cpu".into(),
                    "4".into(),
                    "--quiet".into()
                ]
            )
        );
    }

    /// Field 19 of `/proc/<pid>/stat`, the niceness; the command name
    /// (field 2) holds no space here.
    #[cfg(target_os = "linux")]
    fn niceness(pid: &str) -> i32 {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
        stat.split_whitespace().nth(18).unwrap().parse().unwrap()
    }

    /// `nice` really lowers the priority of the group's workers.
    #[cfg(target_os = "linux")]
    #[test]
    fn nice_lowers_the_priority_of_the_load() {
        let load = BackgroundLoad::spawn(
            OsStr::new("nice"),
            &["-n".into(), "10".into(), "sleep".into(), "30".into()],
            Load::Idle,
        )
        .unwrap();
        let pid = load.child.as_ref().unwrap().id();
        // `nice` sets its priority, then becomes `sleep`: read the
        // niceness once it has (it failed 1 run in 2 when read at once).
        let started = std::time::Instant::now();
        while std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap() != "sleep\n" {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "nice never ran sleep"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        // `nice -n` adds to the niceness of its parent, here the test's
        // (a test run under `nice -n 10` gives 19, the highest).
        let own = niceness("self");
        assert_eq!(niceness(&pid.to_string()), (own + 10).min(19));
        load.stop().unwrap();
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let error =
            BackgroundLoad::spawn(OsStr::new("jarvis-bench-no-such-program"), &[], Load::Idle)
                .unwrap_err();
        assert!(matches!(error, LoadError::Start { .. }), "{error}");
    }

    /// A shell that starts a worker and waits for it, like stress-ng.
    #[cfg(unix)]
    fn sleeping_group() -> BackgroundLoad {
        BackgroundLoad::spawn(
            OsStr::new("sh"),
            &["-c".into(), "sleep 30 & wait".into()],
            Load::Idle,
        )
        .unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn stop_kills_the_workers_too() {
        let load = sleeping_group();
        let started = std::time::Instant::now();
        // `stop` waits for the whole group: it returns at once only if the
        // worker `sleep 30` was killed with its shell.
        load.stop().unwrap();
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[test]
    fn a_load_that_ends_early_is_an_error() {
        let mut load = BackgroundLoad::spawn(
            OsStr::new("sh"),
            &["-c".into(), "exit 3".into()],
            Load::Idle,
        )
        .unwrap();
        let error = load.warm_up(Duration::from_millis(500)).unwrap_err();
        assert!(matches!(error, LoadError::Ended { .. }), "{error}");
        let mut running = sleeping_group();
        running.warm_up(Duration::from_millis(50)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_load_that_ends_during_the_measure_fails_the_stop() {
        // The child stays alive until the test ends it, so no margin of
        // wall-clock time decides whether it outlives the warm-up: a loaded
        // runner ended `sleep 0.2` before the check (JAR-129).
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("end");
        let script = format!(
            "while [ ! -e \"{}\" ]; do sleep 0.01; done",
            marker.display()
        );
        let mut load =
            BackgroundLoad::spawn(OsStr::new("sh"), &["-c".into(), script], Load::Idle).unwrap();
        load.warm_up(Duration::from_millis(10)).unwrap();
        std::fs::write(&marker, b"").unwrap();
        // Poll until the child has ended, bounded: a bug that keeps it
        // running fails the test instead of hanging it.
        let started = std::time::Instant::now();
        loop {
            match load.still_running() {
                Err(LoadError::Ended { .. }) => break,
                Ok(()) => assert!(
                    started.elapsed() < Duration::from_secs(10),
                    "the load never ended"
                ),
                Err(error) => panic!("{error}"),
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let error = load.stop().unwrap_err();
        assert!(matches!(error, LoadError::Ended { .. }), "{error}");
    }
}
