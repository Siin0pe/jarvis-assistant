//! The models folder move (ADR-0243): `modelsFolder.check`, `.move` and
//! `.cancel`, the `modelsFolder.state` event, and the cleanup of the folder
//! a move left at the next start. The disk work is `jarvis-models` behind
//! [`ModelsRelocation`]; the core holds the state, the one move at a time, the
//! installer's pause and the atomic record in `config.toml`.

use std::sync::Arc;
use std::time::Instant;

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, ModelsFolder, ModelsFolderCheck,
    ModelsFolderCopy, ModelsFolderFailure, ModelsFolderInfo, ModelsFolderMove,
    ModelsFolderProgress, ModelsFolderState, ModelsPath, ModelsRelocation, PreviousModelsFolder,
    SettingsStore,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;
use crate::model_install::ModelInstaller;
use crate::models_move::ModelsMoveGate;
use crate::telemetry::TELEMETRY_TICK;

/// Where the models folder and its move stand.
struct State {
    /// The current folder as last read.
    info: Option<ModelsFolderInfo>,
    /// The move under way or the last one.
    moving: ModelsFolderMove,
    /// The move whose setup or copy runs, with its token.
    active: Option<Active>,
    /// The next move's id, for progress and ends that belong to one move.
    next_id: u64,
}

struct Active {
    id: u64,
    cancel: CancellationToken,
}

struct Inner {
    bus: EventBus,
    store: Arc<dyn SettingsStore>,
    location: Arc<dyn ModelsRelocation>,
    installer: Arc<ModelInstaller>,
    gate: Arc<ModelsMoveGate>,
    /// The previous models folders `config.toml` still names, until the
    /// start's cleanup removes each one.
    previous: Mutex<Vec<PreviousModelsFolder>>,
    state: Mutex<State>,
    /// Held while the previous folder is cleaned: a move back into it would
    /// have its files deleted.
    cleaning: Arc<tokio::sync::Mutex<()>>,
}

/// The models folder service: one move at a time, cancelled or failed
/// without touching the folder in use.
#[derive(Clone)]
pub struct ModelsFolderService {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for ModelsFolderService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelsFolderService")
            .field("moving", &self.inner.state.lock().moving)
            .finish_non_exhaustive()
    }
}

impl ModelsFolderService {
    /// The service over `location`, recording through `store` and pausing
    /// `installer`, with `previous` folders to clean at the next start when
    /// earlier moves left any.
    #[must_use]
    pub fn new(
        bus: EventBus,
        store: Arc<dyn SettingsStore>,
        location: Arc<dyn ModelsRelocation>,
        installer: Arc<ModelInstaller>,
        previous: Vec<PreviousModelsFolder>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                bus,
                store,
                location,
                installer,
                gate: Arc::new(ModelsMoveGate::new()),
                previous: Mutex::new(previous),
                state: Mutex::new(State {
                    info: None,
                    moving: ModelsFolderMove::Idle,
                    active: None,
                    next_id: 0,
                }),
                cleaning: Arc::default(),
            }),
        }
    }

    /// The gate a move holds, shared with the installer, the profiles and
    /// the orchestrator at assembly.
    #[must_use]
    pub fn gate(&self) -> Arc<ModelsMoveGate> {
        Arc::clone(&self.inner.gate)
    }

    /// Cleans every previous models folder earlier moves left, removing each
    /// cleaned one from `previousModelsFolder` in `config.toml`; a missing or
    /// unreadable previous folder stays in the list for the next start. Every
    /// file is read again first, which takes minutes: on a task of its own,
    /// so that the model starts meanwhile. A move is refused as busy until
    /// every cleanup ends.
    #[must_use]
    pub fn start(&self) -> JoinHandle<()> {
        // Taken before the task runs: no move starts in between.
        let cleaning = Arc::clone(&self.inner.cleaning).try_lock_owned();
        let service = self.clone();
        tokio::spawn(async move {
            service.clean_previous().await;
            drop(cleaning);
        })
    }

    async fn clean_previous(&self) {
        let pending = std::mem::take(&mut *self.inner.previous.lock());
        for previous in pending {
            match self.inner.location.cleanup(&previous).await {
                Ok(()) => {
                    let store = Arc::clone(&self.inner.store);
                    let written = tokio::task::spawn_blocking(move || {
                        store.clear_previous_models_folder(&previous)
                    })
                    .await;
                    match written {
                        Ok(Ok(())) => {}
                        Ok(Err(err)) => {
                            tracing::warn!(error = %err, "cannot clear previousModelsFolder");
                        }
                        Err(err) => {
                            tracing::warn!(error = %err, "the previous models folder record task failed");
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(
                        failure = ?error.failure,
                        reason = %error.reason,
                        "the previous models folder was not cleaned; the next start tries again"
                    );
                }
            }
        }
    }

    /// Handles `modelsFolder.check`, `.move` and `.cancel`; gives any other
    /// command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not one of these.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let outcome = match command {
            Command::ModelsFolderCheck { folder } => self.check(folder).await,
            Command::ModelsFolderMove { folder } => self.start_move(folder).await,
            Command::ModelsFolderCancel => {
                self.cancel();
                CommandOutcome::Accepted
            }
            other => return Err(other),
        };
        Ok(outcome)
    }

    async fn check(&self, folder: Option<String>) -> CommandOutcome {
        let info = match self.inner.location.info().await {
            Ok(info) => info,
            Err(error) => return rejected(error.failure),
        };
        let destination = match folder {
            Some(folder) => Some(self.inner.location.check(Some(&folder)).await),
            None => None,
        };
        let moving = {
            let mut state = self.inner.state.lock();
            if !matches!(state.moving, ModelsFolderMove::Restarting { .. }) {
                state.info = Some(info.clone());
            }
            state.moving.clone()
        };
        CommandOutcome::ModelsFolder {
            check: ModelsFolderCheck {
                state: ModelsFolderState {
                    folder: info,
                    moving,
                },
                destination,
            },
        }
    }

    async fn start_move(&self, folder: Option<String>) -> CommandOutcome {
        if self.inner.cleaning.try_lock().is_err() {
            return rejected(ModelsFolderFailure::Busy);
        }
        let (id, cancel) = {
            let mut state = self.inner.state.lock();
            if state.active.is_some()
                || matches!(
                    state.moving,
                    ModelsFolderMove::Moving { .. } | ModelsFolderMove::Restarting { .. }
                )
            {
                return rejected(ModelsFolderFailure::Busy);
            }
            let id = state.next_id;
            state.next_id += 1;
            let cancel = CancellationToken::new();
            state.active = Some(Active {
                id,
                cancel: cancel.clone(),
            });
            (id, cancel)
        };
        let info = match self.inner.location.info().await {
            Ok(info) => info,
            Err(error) => {
                self.abort(id);
                return rejected(error.failure);
            }
        };
        let destination = self.inner.location.check(folder.as_deref()).await;
        if let Some(failure) = destination.failure {
            self.abort(id);
            return rejected(failure);
        }
        if cancel.is_cancelled() {
            self.abort(id);
            return CommandOutcome::Accepted;
        }
        if !self.inner.gate.begin() {
            self.abort(id);
            return rejected(ModelsFolderFailure::Busy);
        }
        {
            let mut state = self.inner.state.lock();
            if state.active.as_ref().is_none_or(|active| active.id != id) {
                self.inner.gate.end();
                return rejected(ModelsFolderFailure::Busy);
            }
            state.info = Some(info.clone());
            state.moving = ModelsFolderMove::Moving {
                destination: destination.folder.clone(),
                done_bytes: jarvis_protocol::Bytes::new(0),
                total_bytes: destination.needed_bytes,
            };
            self.publish(&state);
        }
        let service = self.clone();
        let destination = destination.folder;
        tokio::spawn(async move {
            service
                .run_move(id, cancel, folder, info, destination)
                .await;
        });
        CommandOutcome::Accepted
    }

    async fn run_move(
        &self,
        id: u64,
        cancel: CancellationToken,
        folder: Option<String>,
        current: ModelsFolderInfo,
        destination: String,
    ) {
        self.inner.installer.pause_for_move().await;
        if cancel.is_cancelled() {
            self.finish_cancelled(id).await;
            return;
        }
        let progress: Arc<dyn Fn(ModelsFolderProgress) + Send + Sync> = {
            let service = self.clone();
            let destination = destination.clone();
            let last = Mutex::new(None::<Instant>);
            Arc::new(move |progress: ModelsFolderProgress| {
                let now = Instant::now();
                let publish = {
                    let mut last = last.lock();
                    let whole = progress.done_bytes.get() >= progress.total_bytes.get();
                    let due = last
                        .as_ref()
                        .is_none_or(|then| now.duration_since(*then) >= TELEMETRY_TICK);
                    if whole || due {
                        *last = Some(now);
                        true
                    } else {
                        false
                    }
                };
                if publish {
                    service.publish_moving(id, &destination, progress);
                }
            })
        };
        let result = self
            .inner
            .location
            .copy(folder.as_deref(), progress, cancel.clone())
            .await;
        match result {
            Ok(ModelsFolderCopy::Cancelled) => self.finish_cancelled(id).await,
            Err(error) => {
                tracing::warn!(
                    failure = ?error.failure,
                    reason = %error.reason,
                    "the models folder was not moved"
                );
                self.finish_failed(id, error.failure).await;
            }
            Ok(ModelsFolderCopy::Moved {
                folder: moved,
                copied,
            }) => {
                if cancel.is_cancelled() {
                    self.finish_cancelled(id).await;
                    return;
                }
                self.commit_move(id, folder.as_deref(), &current, moved, copied)
                    .await;
            }
        }
    }

    async fn commit_move(
        &self,
        id: u64,
        chosen: Option<&str>,
        current: &ModelsFolderInfo,
        moved: String,
        copied: bool,
    ) {
        let key = match chosen {
            None => Ok(None),
            Some(_) => ModelsFolder::parse(&moved).map(Some),
        };
        let key = match key {
            Ok(key) => key,
            Err(reason) => {
                tracing::error!(%reason, path = %moved, "the moved folder is not a modelsFolder");
                self.finish_failed(id, ModelsFolderFailure::Other).await;
                return;
            }
        };
        let destination_path = match ModelsPath::parse(&moved) {
            Ok(path) => path,
            Err(reason) => {
                tracing::error!(%reason, path = %moved, "the moved folder path cannot be recorded");
                self.finish_failed(id, ModelsFolderFailure::Other).await;
                return;
            }
        };
        let previous = if copied {
            match PreviousModelsFolder::parse(&current.folder) {
                Ok(path) => Some(path),
                Err(reason) => {
                    tracing::error!(%reason, path = %current.folder, "the old folder path cannot be recorded");
                    self.finish_failed(id, ModelsFolderFailure::Other).await;
                    return;
                }
            }
        } else {
            None
        };
        let store = Arc::clone(&self.inner.store);
        let recorded = tokio::task::spawn_blocking(move || {
            store.save_models_folder(key.as_ref(), &destination_path, previous.as_ref())
        })
        .await;
        match recorded {
            Ok(Ok(())) => self.finish_restarting(id, &moved),
            Ok(Err(err)) => {
                tracing::error!(error = %err, "cannot record the models folder move");
                self.finish_failed(id, ModelsFolderFailure::Store).await;
            }
            Err(err) => {
                tracing::error!(error = %err, "the models folder record task failed");
                self.finish_failed(id, ModelsFolderFailure::Store).await;
            }
        }
    }

    fn cancel(&self) {
        let state = self.inner.state.lock();
        if let Some(active) = &state.active {
            active.cancel.cancel();
        }
    }

    fn publish_moving(&self, id: u64, destination: &str, progress: ModelsFolderProgress) {
        let mut state = self.inner.state.lock();
        if state.active.as_ref().is_none_or(|active| active.id != id) {
            return;
        }
        state.moving = ModelsFolderMove::Moving {
            // A copy: the move keeps its destination for the next progress.
            destination: destination.to_owned(),
            done_bytes: progress.done_bytes,
            total_bytes: progress.total_bytes,
        };
        self.publish(&state);
    }

    fn publish(&self, state: &State) {
        if let Some(info) = &state.info {
            self.inner.bus.publish(
                None,
                Event::ModelsFolderState {
                    state: ModelsFolderState {
                        folder: info.clone(),
                        // Copies: the event owns them, the state keeps them.
                        moving: state.moving.clone(),
                    },
                },
            );
        }
    }

    fn abort(&self, id: u64) {
        let mut state = self.inner.state.lock();
        if state.active.as_ref().is_some_and(|active| active.id == id) {
            state.active = None;
        }
    }

    fn finish_restarting(&self, id: u64, destination: &str) {
        let mut state = self.inner.state.lock();
        if state.active.as_ref().is_none_or(|active| active.id != id) {
            return;
        }
        state.active = None;
        state.moving = ModelsFolderMove::Restarting {
            // A copy: the caller lends the path it moved to.
            destination: destination.to_owned(),
        };
        self.publish(&state);
    }

    async fn finish_cancelled(&self, id: u64) {
        {
            let mut state = self.inner.state.lock();
            if state.active.as_ref().is_none_or(|active| active.id != id) {
                return;
            }
            state.active = None;
            state.moving = ModelsFolderMove::Cancelled;
            self.inner.gate.end();
            self.publish(&state);
        }
        self.inner.installer.recheck().await;
    }

    async fn finish_failed(&self, id: u64, failure: ModelsFolderFailure) {
        {
            let mut state = self.inner.state.lock();
            if state.active.as_ref().is_none_or(|active| active.id != id) {
                return;
            }
            state.active = None;
            state.moving = ModelsFolderMove::Failed { failure };
            self.inner.gate.end();
            self.publish(&state);
        }
        self.inner.installer.recheck().await;
    }
}

fn rejected(failure: ModelsFolderFailure) -> CommandOutcome {
    CommandOutcome::Rejected {
        error: CommandError::ModelsFolderFailed { failure },
    }
}
