//! The models folder service (ADR-0128): `modelsFolder.check`, `.move`,
//! `.cancel`, `modelsFolder.state`, the cleanup at the next start and the
//! installer's refusal during a move.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_core::{EventBus, ModelInstaller, ModelsFolderService};
use jarvis_protocol::mock::{MockModelStore, MockSettingsStore};
use jarvis_protocol::{
    Bytes, Command, CommandError, CommandOutcome, Event, ModelsFolderCopy, ModelsFolderDestination,
    ModelsFolderError, ModelsFolderFailure, ModelsFolderInfo, ModelsFolderMove,
    ModelsFolderProgress, ModelsFolderState, ModelsPath, ModelsRelocation, PreviousModelsFolder,
    SettingsStore,
};
use parking_lot::Mutex;
use tokio::sync::{Notify, oneshot};
use tokio_util::sync::CancellationToken;

enum Copy {
    Moved {
        folder: String,
        copied: bool,
    },
    Failed(ModelsFolderFailure),
    Waiting {
        folder: String,
        started: Option<oneshot::Sender<()>>,
        release: Arc<Notify>,
    },
}

struct FakeLocation {
    info: ModelsFolderInfo,
    destination: ModelsFolderDestination,
    copy: Mutex<Option<Copy>>,
    cleanups: Mutex<Vec<PreviousModelsFolder>>,
    fail_cleanup_for: Vec<PreviousModelsFolder>,
    cleanup_fails: bool,
}

impl FakeLocation {
    fn new(info: ModelsFolderInfo, destination: ModelsFolderDestination, copy: Copy) -> Self {
        Self {
            info,
            destination,
            copy: Mutex::new(Some(copy)),
            cleanups: Mutex::new(Vec::new()),
            fail_cleanup_for: Vec::new(),
            cleanup_fails: false,
        }
    }
}

#[async_trait]
impl ModelsRelocation for FakeLocation {
    async fn info(&self) -> Result<ModelsFolderInfo, ModelsFolderError> {
        Ok(self.info.clone())
    }

    async fn check(&self, chosen: Option<&str>) -> ModelsFolderDestination {
        let mut destination = self.destination.clone();
        if let Some(chosen) = chosen {
            destination.folder = PathBuf::from(chosen)
                .join("Jarvis")
                .join("models")
                .to_string_lossy()
                .into_owned();
        }
        destination
    }

    async fn copy(
        &self,
        _chosen: Option<&str>,
        progress: Arc<dyn Fn(ModelsFolderProgress) + Send + Sync>,
        cancel: CancellationToken,
    ) -> Result<ModelsFolderCopy, ModelsFolderError> {
        let behavior = self.copy.lock().take().ok_or_else(|| {
            ModelsFolderError::new(ModelsFolderFailure::Other, "the fake copies once")
        })?;
        match behavior {
            Copy::Moved { folder, copied } => {
                progress(ModelsFolderProgress {
                    done_bytes: self.info.size_bytes,
                    total_bytes: self.info.size_bytes,
                });
                Ok(ModelsFolderCopy::Moved { folder, copied })
            }
            Copy::Failed(failure) => Err(ModelsFolderError::new(failure, "the fake refused")),
            Copy::Waiting {
                folder,
                started,
                release,
            } => {
                if let Some(started) = started
                    && started.send(()).is_err()
                {
                    return Ok(ModelsFolderCopy::Cancelled);
                }
                tokio::select! {
                    () = release.notified() => Ok(ModelsFolderCopy::Moved { folder, copied: true }),
                    () = cancel.cancelled() => Ok(ModelsFolderCopy::Cancelled),
                }
            }
        }
    }

    async fn cleanup(&self, previous: &PreviousModelsFolder) -> Result<(), ModelsFolderError> {
        self.cleanups.lock().push(previous.clone());
        if self.cleanup_fails || self.fail_cleanup_for.contains(previous) {
            Err(ModelsFolderError::new(
                ModelsFolderFailure::Folder,
                "the old folder is missing",
            ))
        } else {
            Ok(())
        }
    }
}

fn path(parts: &[&str]) -> String {
    let mut path = std::env::temp_dir();
    for part in parts {
        path.push(part);
    }
    path.to_string_lossy().into_owned()
}

fn current_path() -> String {
    path(&["jarvis-515-test", "data", "Jarvis", "models"])
}

fn chosen_path() -> String {
    path(&["jarvis-515-test", "new"])
}

fn target_path() -> String {
    PathBuf::from(chosen_path())
        .join("Jarvis")
        .join("models")
        .to_string_lossy()
        .into_owned()
}

fn info(present: bool) -> ModelsFolderInfo {
    ModelsFolderInfo {
        folder: current_path(),
        size_bytes: Bytes::new(1_000_000),
        free_bytes: Some(Bytes::new(10_000_000)),
        present,
        is_default: true,
    }
}

fn destination(failure: Option<ModelsFolderFailure>) -> ModelsFolderDestination {
    ModelsFolderDestination {
        folder: target_path(),
        needed_bytes: Bytes::new(1_000_000),
        free_bytes: Some(Bytes::new(10_000_000)),
        failure,
    }
}

fn service(
    bus: &EventBus,
    location: Arc<dyn ModelsRelocation>,
    store: &Arc<MockSettingsStore>,
    installer: &Arc<ModelInstaller>,
    previous: Vec<PreviousModelsFolder>,
) -> ModelsFolderService {
    ModelsFolderService::new(
        bus.clone(),
        Arc::clone(store) as _,
        location,
        Arc::clone(installer),
        previous,
    )
}

fn installer(bus: &EventBus) -> Arc<ModelInstaller> {
    Arc::new(ModelInstaller::new(
        bus.clone(),
        Arc::new(MockModelStore::installed()),
    ))
}

async fn until_state<F>(
    events: &mut tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    wanted: F,
) -> ModelsFolderState
where
    F: Fn(&ModelsFolderState) -> bool,
{
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let envelope = events.recv().await.unwrap();
            if let Event::ModelsFolderState { state } = envelope.event
                && wanted(&state)
            {
                return state;
            }
        }
    })
    .await
    .expect("the modelsFolder.state event never came")
}

#[tokio::test]
async fn check_answers_the_current_folder_and_the_destination() {
    let bus = EventBus::new();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let location = Arc::new(FakeLocation::new(
        info(true),
        destination(None),
        Copy::Moved {
            folder: target_path(),
            copied: true,
        },
    ));
    let service = service(&bus, location, &store, &installer, Vec::new());

    let outcome = service
        .try_handle(Command::ModelsFolderCheck { folder: None })
        .await
        .unwrap();
    let CommandOutcome::ModelsFolder { check } = outcome else {
        panic!("not a check: {outcome:?}");
    };
    assert_eq!(check.state.folder, info(true));
    assert_eq!(check.state.moving, ModelsFolderMove::Idle);
    assert_eq!(check.destination, None);

    let outcome = service
        .try_handle(Command::ModelsFolderCheck {
            folder: Some(chosen_path()),
        })
        .await
        .unwrap();
    let CommandOutcome::ModelsFolder { check } = outcome else {
        panic!("not a check: {outcome:?}");
    };
    assert_eq!(check.destination.unwrap().folder, target_path());
}

#[tokio::test]
async fn a_move_publishes_restarting_and_records_both_folders() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let location = Arc::new(FakeLocation::new(
        info(true),
        destination(None),
        Copy::Moved {
            folder: target_path(),
            copied: true,
        },
    ));
    let service = service(&bus, location, &store, &installer, Vec::new());
    installer.guard_moves(service.gate());

    let outcome = service
        .try_handle(Command::ModelsFolderMove {
            folder: Some(chosen_path()),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    let state = until_state(&mut events, |state| {
        matches!(state.moving, ModelsFolderMove::Restarting { .. })
    })
    .await;
    assert!(matches!(
        state.moving,
        ModelsFolderMove::Restarting { destination } if destination == target_path()
    ));
    assert_eq!(
        store.models_folder().unwrap().text(),
        ModelsPath::parse(&target_path()).unwrap().text()
    );
    let expected_previous = PreviousModelsFolder::parse(&current_path()).unwrap();
    assert_eq!(store.previous_models_folders(), vec![expected_previous]);
    assert!(service.gate().moving(), "the gate stays until the restart");
    let again = service
        .try_handle(Command::ModelsFolderMove {
            folder: Some(path(&["jarvis-515-test", "other"])),
        })
        .await
        .unwrap();
    assert_eq!(
        again,
        CommandOutcome::Rejected {
            error: CommandError::ModelsFolderFailed {
                failure: ModelsFolderFailure::Busy,
            }
        }
    );
}

#[tokio::test]
async fn a_running_move_refuses_downloads_and_cancel_keeps_the_old_folder() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let (started_tx, started_rx) = oneshot::channel();
    let release = Arc::new(Notify::new());
    let location = Arc::new(FakeLocation::new(
        info(true),
        destination(None),
        Copy::Waiting {
            folder: target_path(),
            started: Some(started_tx),
            release,
        },
    ));
    let service = service(&bus, location, &store, &installer, Vec::new());
    installer.guard_moves(service.gate());

    let outcome = service
        .try_handle(Command::ModelsFolderMove {
            folder: Some(chosen_path()),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    started_rx.await.unwrap();
    let state = until_state(&mut events, |state| {
        matches!(state.moving, ModelsFolderMove::Moving { .. })
    })
    .await;
    assert!(matches!(state.moving, ModelsFolderMove::Moving { .. }));

    let refused = installer.try_handle(Command::ModelsDownload).await.unwrap();
    assert!(matches!(
        refused,
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument { .. }
        }
    ));

    let cancelled = service
        .try_handle(Command::ModelsFolderCancel)
        .await
        .unwrap();
    assert_eq!(cancelled, CommandOutcome::Accepted);
    let state = until_state(&mut events, |state| {
        state.moving == ModelsFolderMove::Cancelled
    })
    .await;
    assert_eq!(state.moving, ModelsFolderMove::Cancelled);
    assert!(!service.gate().moving(), "cancel releases the gate");
    assert_eq!(store.saves(), 0, "nothing was recorded");
    assert!(store.previous_models_folders().is_empty());
}

#[tokio::test]
async fn a_failed_move_keeps_the_current_folder_and_releases_the_gate() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let location = Arc::new(FakeLocation::new(
        info(true),
        destination(None),
        Copy::Failed(ModelsFolderFailure::DiskFull),
    ));
    let service = service(&bus, location, &store, &installer, Vec::new());
    installer.guard_moves(service.gate());

    assert_eq!(
        service
            .try_handle(Command::ModelsFolderMove {
                folder: Some(chosen_path()),
            })
            .await
            .unwrap(),
        CommandOutcome::Accepted
    );
    let state = until_state(&mut events, |state| {
        state.moving
            == ModelsFolderMove::Failed {
                failure: ModelsFolderFailure::DiskFull,
            }
    })
    .await;
    assert_eq!(
        state.moving,
        ModelsFolderMove::Failed {
            failure: ModelsFolderFailure::DiskFull
        }
    );
    assert!(!service.gate().moving());
    assert_eq!(store.saves(), 0);
}

#[tokio::test]
async fn a_refused_destination_is_rejected_before_any_copy() {
    let bus = EventBus::new();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let location = Arc::new(FakeLocation::new(
        info(true),
        destination(Some(ModelsFolderFailure::DiskFull)),
        Copy::Moved {
            folder: target_path(),
            copied: true,
        },
    ));
    let service = service(&bus, location, &store, &installer, Vec::new());
    assert_eq!(
        service
            .try_handle(Command::ModelsFolderMove {
                folder: Some(chosen_path()),
            })
            .await
            .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::ModelsFolderFailed {
                failure: ModelsFolderFailure::DiskFull,
            }
        }
    );
    assert!(!service.gate().moving());
}

#[tokio::test]
async fn start_cleans_the_previous_folder_and_clears_its_key() {
    let bus = EventBus::new();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let old = path(&["jarvis-515-test", "old", "Jarvis", "models"]);
    let previous = PreviousModelsFolder::parse(&old).unwrap();
    let location = Arc::new(FakeLocation::new(
        info(true),
        destination(None),
        Copy::Moved {
            folder: target_path(),
            copied: true,
        },
    ));
    let calls = Arc::clone(&location);
    let service = service(&bus, location, &store, &installer, vec![previous.clone()]);
    service.start().await.unwrap();
    assert_eq!(*calls.cleanups.lock(), vec![previous]);
    assert!(store.previous_models_folders().is_empty());
}

#[tokio::test]
async fn a_failed_cleanup_keeps_the_previous_folder_key() {
    let bus = EventBus::new();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let old = path(&["jarvis-515-test", "old", "Jarvis", "models"]);
    let previous = PreviousModelsFolder::parse(&old).unwrap();
    let destination_path = ModelsPath::parse(&target_path()).unwrap();
    store
        .save_models_folder(None, &destination_path, Some(&previous))
        .unwrap();
    let saves = store.saves();
    let mut location = FakeLocation::new(
        info(true),
        destination(None),
        Copy::Moved {
            folder: target_path(),
            copied: true,
        },
    );
    location.cleanup_fails = true;
    let service = service(
        &bus,
        Arc::new(location),
        &store,
        &installer,
        vec![previous.clone()],
    );
    service.start().await.unwrap();
    assert_eq!(store.previous_models_folders(), vec![previous]);
    assert_eq!(store.saves(), saves, "the key was not cleared");
}

#[tokio::test]
async fn start_cleans_each_previous_folder_and_keeps_only_the_failed_ones() {
    let bus = EventBus::new();
    let store = Arc::new(MockSettingsStore::new(true));
    let installer = installer(&bus);
    let first_path = path(&["jarvis-515-test", "first", "Jarvis", "models"]);
    let second_path = path(&["jarvis-515-test", "second", "Jarvis", "models"]);
    let first = PreviousModelsFolder::parse(&first_path).unwrap();
    let second = PreviousModelsFolder::parse(&second_path).unwrap();
    let destination_path = ModelsPath::parse(&target_path()).unwrap();
    store
        .save_models_folder(None, &destination_path, Some(&first))
        .unwrap();
    store
        .save_models_folder(None, &destination_path, Some(&second))
        .unwrap();
    let mut location = FakeLocation::new(
        info(true),
        destination(None),
        Copy::Moved {
            folder: target_path(),
            copied: true,
        },
    );
    location.fail_cleanup_for.push(first.clone());
    let location = Arc::new(location);
    let calls = Arc::clone(&location);
    let service = service(
        &bus,
        location,
        &store,
        &installer,
        vec![first.clone(), second.clone()],
    );

    service.start().await.unwrap();

    assert_eq!(*calls.cleanups.lock(), vec![first.clone(), second]);
    assert_eq!(store.previous_models_folders(), vec![first]);
}
