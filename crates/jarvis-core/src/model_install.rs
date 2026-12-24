//! The installation of the models Jarvis needs (spec §6.6, §6.8):
//! at start, what is missing is downloaded through the [`ModelStore`], one
//! model at a time, and `models.state` tells the HUD's first start screen
//! where it stands. `models.pause` stops the download at once, keeping the
//! bytes received; `models.download` resumes it, or tries a failed model
//! again. A model already installed in the version `models.lock` names is
//! never downloaded again, an update of Jarvis included: the store proves
//! it without hashing the file.
//!
//! A failed model is not tried again by itself: the others go on,
//! and the run ends `failed` until the user asks again.
//!
//! When the language model, or its vision projector, goes from downloading
//! to ready, the installer tells a [`ModelReady`] hook, which starts the
//! model server again on the profile that names it (ADR-0071).

use std::sync::{Arc, OnceLock};

use jarvis_protocol::{
    Command, CommandOutcome, InstallPhase, ModelInstall, ModelItemStatus, ModelStore,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;
use crate::models_move::{ModelsMoveGate, moving_error};

mod ready;
mod run;
mod state;

pub use ready::{ListeningReady, ModelReady};
pub use run::PROGRESS_TICK;
use run::supervise;
use state::{Run, Shared, State};

/// Installs the models Jarvis needs and reports it on the bus.
pub struct ModelInstaller {
    shared: Arc<Shared>,
    /// The run under way or the last one, awaited before the next starts:
    /// an archive still unpacking after a pause holds the models folder.
    /// An async lock, held by `models.download` while it waits for it;
    /// `State::running`, set before, keeps a second run from starting.
    run: tokio::sync::Mutex<Option<Run>>,
    /// Held by a models folder move, once assembly gives it.
    move_gate: OnceLock<Arc<ModelsMoveGate>>,
}

impl std::fmt::Debug for ModelInstaller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelInstaller")
            .field("phase", &self.shared.state.lock().install.phase)
            .finish_non_exhaustive()
    }
}

impl ModelInstaller {
    /// The installation of `store`'s models, reported on `bus`. Nothing is
    /// read before [`start`](Self::start).
    #[must_use]
    pub fn new(bus: EventBus, store: Arc<dyn ModelStore>) -> Self {
        Self {
            shared: Arc::new(Shared {
                bus,
                store,
                ready: OnceLock::new(),
                listening: OnceLock::new(),
                voice: tokio::sync::watch::channel(false).0,
                state: Mutex::new(State {
                    install: ModelInstall::new(InstallPhase::Checking, Vec::new()),
                    running: None,
                }),
            }),
            run: tokio::sync::Mutex::new(None),
            move_gate: OnceLock::new(),
        }
    }

    /// Gives the installer the gate a models folder move holds, so
    /// downloads and rechecks wait for it (ADR-0128). Set once, at
    /// assembly.
    pub fn guard_moves(&self, gate: Arc<ModelsMoveGate>) {
        if self.move_gate.set(gate).is_err() {
            tracing::warn!("the installer already has a move gate");
        }
    }

    /// Whether a models folder move holds the installer.
    fn moving(&self) -> bool {
        self.move_gate.get().is_some_and(|gate| gate.moving())
    }

    /// Tells `hook` each time a language model or a vision projector goes
    /// from downloading to ready. One hook: a second call is
    /// ignored.
    pub fn on_ready(&self, hook: Arc<dyn ModelReady>) {
        if self.shared.ready.set(hook).is_err() {
            tracing::warn!("the installer already has a hook for ready models");
        }
    }

    /// Tells `hook` when the last listening model becomes ready.
    /// One hook: a second call is ignored.
    pub fn on_listening_ready(&self, hook: Arc<dyn ListeningReady>) {
        if self.shared.listening.set(hook).is_err() {
            tracing::warn!("the installer already has a hook for the listening models");
        }
    }

    /// Returns once every model of the voice is installed: the listening
    /// models and the voices of speech synthesis. A first launch opens the
    /// voice then, for the journey's voice test and its microphone step.
    /// Cancel safe.
    pub async fn voice_installed(&self) {
        let mut ready = self.shared.voice.subscribe();
        // The sender lives as long as `self`, which this call borrows.
        if ready.wait_for(|ready| *ready).await.is_err() {
            tracing::debug!("the installation's state is gone");
        }
    }

    /// Reads what is installed (`checking`), then downloads what is missing
    /// (`running`), or reports every model `ready`. Returns once the run is
    /// started, not ended.
    pub async fn start(&self) {
        self.download().await;
    }

    /// Reads what is installed again, then downloads what is missing: the
    /// models wanted changed (the journey's model step was left). Waits for
    /// a run under way to end first; [`reselect`](Self::reselect) stops it.
    pub async fn recheck(&self) {
        if self.moving() {
            tracing::debug!("the models folder is being moved: recheck skipped");
            return;
        }
        {
            let mut run = self.run.lock().await;
            if let Some(last) = run.take() {
                finish(last.task).await;
            }
        }
        {
            let mut state = self.shared.state.lock();
            if state.running.is_some() {
                return;
            }
            state.install.items.clear();
            state.install.phase = InstallPhase::Checking;
        }
        if self.moving() {
            return;
        }
        self.download().await;
    }

    /// The models wanted changed while a run may be under way (a
    /// recognition model chosen, then another): stops the run at once,
    /// keeping the bytes received, then reads what is installed again and
    /// downloads what the selection misses. A model the selection dropped
    /// is not downloaded to its end first.
    pub async fn reselect(&self) {
        if self.moving() {
            tracing::debug!("the models folder is being moved: reselect skipped");
            return;
        }
        self.pause();
        self.recheck().await;
    }

    /// Pauses the installation and waits for its run to end, for a models
    /// folder move (ADR-0128): an archive already unpacking holds the
    /// models folder until it ends.
    pub async fn pause_for_move(&self) {
        self.pause();
        let mut run = self.run.lock().await;
        if let Some(last) = run.take() {
            finish(last.task).await;
        }
    }

    /// The installation now.
    #[must_use]
    pub fn state(&self) -> ModelInstall {
        self.shared.state.lock().install.clone()
    }

    /// Handles `models.download` and `models.pause`; gives any other
    /// command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the installer's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::ModelsDownload if self.moving() => {
                return Ok(CommandOutcome::Rejected {
                    error: moving_error(),
                });
            }
            Command::ModelsDownload => self.download().await,
            Command::ModelsPause => self.pause(),
            other => return Err(other),
        }
        Ok(CommandOutcome::Accepted)
    }

    /// Starts a run, unless one runs or every model is installed. Reads
    /// the models folder again first when it could not be read. Reports
    /// the run at once, before waiting for the last one to end (an archive
    /// a pause could not stop may still unpack): a pause meanwhile cancels
    /// it, and it does not start.
    async fn download(&self) {
        if self.moving() {
            return;
        }
        let token = CancellationToken::new();
        {
            let mut state = self.shared.state.lock();
            if self.moving()
                || state.running.is_some()
                || state.install.phase == InstallPhase::Ready
            {
                return;
            }
            state.running = Some(token.clone());
            state.install.phase = if state.install.items.is_empty() {
                InstallPhase::Checking
            } else {
                InstallPhase::Running
            };
            state.install.error = None;
            self.shared.publish(&state.install);
        }
        let mut run = self.run.lock().await;
        if let Some(last) = run.take() {
            finish(last.task).await;
        }
        if token.is_cancelled() {
            return;
        }
        let task = tokio::spawn(supervise(Arc::clone(&self.shared), token.clone()));
        *run = Some(Run {
            task,
            _stop: token.drop_guard(),
        });
    }

    /// Stops the run under way at once and reports it `paused`; the bytes
    /// received are kept. Does not wait for the run to end: the next
    /// `models.download` does.
    fn pause(&self) {
        let mut state = self.shared.state.lock();
        let Some(token) = state.running.take() else {
            return;
        };
        token.cancel();
        let install = &mut state.install;
        install.phase = InstallPhase::Paused;
        install.remaining_ms = None;
        for item in &mut install.items {
            if item.status == ModelItemStatus::Downloading {
                item.status = ModelItemStatus::Waiting;
            }
        }
        self.shared.publish(install);
    }
}

/// Waits for a run's task; its panic was reported by its supervisor.
async fn finish(task: JoinHandle<()>) {
    if let Err(err) = task.await {
        tracing::error!(error = %err, "the models' installation task failed");
    }
}
