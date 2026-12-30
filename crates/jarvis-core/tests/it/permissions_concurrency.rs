//! The permission gate does no blocking I/O on the async threads and holds
//! no lock over the disk (ADR-0024): a slow save or a slow path
//! leaves the settings free.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::permissions as support;

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use fakes::{FakeTools, calls, context, returns, run, says};
use jarvis_core::{AgentLoop, EventBus, OwnFolders, PathLookup, PathResolver, PermissionGate};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Engine, PermissionSettings, PermissionStore,
    PluginEngineSpec, PluginId, StoreError,
};
use support::{DATA, MODELS, Paths, Saved, asking, policies, ran, settings};

/// A store that takes `SLOW` to save, and says when it starts.
#[derive(Debug)]
struct SlowStore(std::sync::mpsc::SyncSender<()>);

const SLOW: Duration = Duration::from_millis(500);

impl PermissionStore for SlowStore {
    fn save(&self, _settings: &PermissionSettings) -> Result<(), StoreError> {
        self.0.send(()).unwrap();
        std::thread::sleep(SLOW);
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_save_holds_no_lock_and_no_async_thread() {
    // The file is written on a blocking thread, outside the settings' lock:
    // reading the settings meanwhile does not wait for the disk.
    let (started, saving) = std::sync::mpsc::sync_channel(1);
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(Paths),
        Arc::new(SlowStore(started)),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[],
        },
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let update = tokio::spawn({
        let gate = gate.clone();
        async move {
            gate.try_handle(Command::PermissionUpdate {
                settings: asking(&["files.read"]),
            })
            .await
            .unwrap()
        }
    });
    tokio::task::spawn_blocking(move || saving.recv().unwrap())
        .await
        .unwrap();
    let start = Instant::now();
    let CommandOutcome::PermissionSettings { settings, .. } =
        gate.try_handle(Command::PermissionSettings).await.unwrap()
    else {
        panic!("no settings");
    };
    assert!(start.elapsed() < SLOW / 5, "{:?}", start.elapsed());
    assert_eq!(settings.rules, asking(&["files.read"]).rules);
    assert_eq!(update.await.unwrap(), CommandOutcome::Accepted);
}

/// Resolves like [`Paths`], but takes `SLOW` for a path with `slow` in it,
/// and says when it starts.
#[derive(Debug)]
struct SlowPaths(std::sync::mpsc::SyncSender<()>);

impl PathResolver for SlowPaths {
    fn canonicalize(&self, path: &str, lookup: PathLookup) -> io::Result<String> {
        if path.contains("slow") {
            self.0.send(()).unwrap();
            std::thread::sleep(SLOW);
        }
        Paths.canonicalize(path, lookup)
    }

    fn holds_entries(&self, path: &str) -> io::Result<bool> {
        Paths.holds_entries(path)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_updates_on_one_revision_leave_one_accepted_and_one_conflict() {
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(Paths),
        Arc::new(Saved::default()),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[],
        },
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let update = || {
        let gate = gate.clone();
        tokio::spawn(async move {
            gate.try_handle(Command::PermissionUpdate {
                settings: asking(&["files.read"]),
            })
            .await
            .unwrap()
        })
    };

    let (first, second) = tokio::join!(update(), update());
    let outcomes = [first.unwrap(), second.unwrap()];
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| **outcome == CommandOutcome::Accepted)
            .count(),
        1,
        "{outcomes:?}"
    );
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| matches!(
                outcome,
                CommandOutcome::Rejected {
                    error: CommandError::Conflict { current: 1 }
                }
            ))
            .count(),
        1,
        "{outcomes:?}"
    );
    let CommandOutcome::PermissionSettings { settings, .. } =
        gate.try_handle(Command::PermissionSettings).await.unwrap()
    else {
        panic!("no settings");
    };
    assert_eq!(settings.revision, 1, "the revision moved once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_step_resolves_its_paths_on_a_snapshot_without_a_lock() {
    // A step resolves its paths on a blocking thread from a snapshot of the
    // state: an update meanwhile does not wait for the disk, and the step
    // keeps the settings it started with (a read runs with no card), never half of
    // the new ones.
    let (started, resolving) = std::sync::mpsc::sync_channel(1);
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(SlowPaths(started)),
        Arc::new(Saved::default()),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[],
        },
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let model = fakes::model(vec![
        calls(&[("files.read", r#"{"path":"/real/slow.txt"}"#)]),
        says(&["ok"]),
    ]);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns("text"))]);
    let engine = Arc::new(AgentLoop::new(
        model,
        Arc::<FakeTools>::clone(&tools),
        Arc::new(gate.clone()),
    ));
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.files"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: policies(),
        })
        .await
        .unwrap();
    let turn = tokio::spawn({
        let engine = Arc::clone(&engine);
        async move { run(&engine, context("lis slow.txt", vec![])).await }
    });
    tokio::task::spawn_blocking(move || resolving.recv().unwrap())
        .await
        .unwrap();
    let start = Instant::now();
    let outcome = gate
        .try_handle(Command::PermissionUpdate {
            settings: asking(&["files.read"]),
        })
        .await
        .unwrap();
    assert!(start.elapsed() < SLOW / 5, "{:?}", start.elapsed());
    assert_eq!(outcome, CommandOutcome::Accepted);
    tokio::time::timeout(Duration::from_secs(5), turn)
        .await
        .expect("the step waited for a card: it read the new settings")
        .unwrap();
    assert_eq!(ran(&tools), ["/real/slow.txt"]);
}
