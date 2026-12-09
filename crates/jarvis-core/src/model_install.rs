//! The installation of the models Jarvis needs (spec §6.6, §6.8; JAR-37):
//! at start, what is missing is downloaded through the [`ModelStore`], one
//! model at a time, and `models.state` tells the HUD's first start screen
//! where it stands. `models.pause` stops the download at once, keeping the
//! bytes received; `models.download` resumes it, or tries a failed model
//! again. A model already installed in the version `models.lock` names is
//! never downloaded again, an update of Jarvis included: the store proves
//! it without hashing the file.
//!
//! A failed model is not tried again by itself (JAR-82): the others go on,
//! and the run ends `failed` until the user asks again.
//!
//! When the language model, or its vision projector, goes from downloading
//! to ready, the installer tells a [`ModelReady`] hook, which starts the
//! model server again on the profile that names it (JAR-253, ADR-0071).

use std::sync::{Arc, OnceLock};

use jarvis_protocol::{
    Command, CommandOutcome, Event, InstallOutcome, InstallPhase, InstallProgress, ModelInstall,
    ModelItem, ModelItemStatus, ModelPart, ModelStore, NeededModel,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::events::EventBus;
use crate::telemetry::TELEMETRY_TICK;

/// Time between two progress reports of a download: the telemetry's tick
/// (spec §6.7, 1 s), so a lagging HUD finds at most one report a second in
/// the bus's 1,024 events. A model that starts, ends or fails is reported
/// at once. Proposed (JAR-37).
pub const PROGRESS_TICK: std::time::Duration = TELEMETRY_TICK;

/// What the installer tells when a language model or a vision projector it
/// installed is ready (JAR-253): the profile that names it starts its
/// server again. The core's `ProfileManager` is the one; a test gives a
/// fake.
pub trait ModelReady: Send + Sync {
    /// The model `model_id`, of `part` (language or vision), went from
    /// downloading to ready; `ready` holds the ids of every language and
    /// vision model that is ready now, that one included. Called outside
    /// the installer's lock, inside the async runtime.
    fn ready(&self, model_id: &str, part: ModelPart, ready: &[String]);
}

/// Installs the models Jarvis needs and reports it on the bus.
pub struct ModelInstaller {
    shared: Arc<Shared>,
    /// The run under way or the last one, awaited before the next starts:
    /// an archive still unpacking after a pause holds the models folder.
    /// An async lock, held by `models.download` while it waits for it;
    /// `State::running`, set before, keeps a second run from starting.
    run: tokio::sync::Mutex<Option<Run>>,
}

/// What the run's task shares with the commands.
struct Shared {
    bus: EventBus,
    store: Arc<dyn ModelStore>,
    /// Told when a language model or a vision projector became ready; set
    /// once, at assembly.
    ready: OnceLock<Arc<dyn ModelReady>>,
    /// The installation as last published, with the token of the run that
    /// may change it. Each change is published under this lock, so the
    /// events leave in the order of the changes.
    state: Mutex<State>,
}

struct State {
    install: ModelInstall,
    /// The token of the run under way; `None` when none runs. A pause
    /// cancels it under this lock: no change of that run is published
    /// afterwards.
    running: Option<CancellationToken>,
}

/// A run: its task, and the guard that stops it when the installer drops.
struct Run {
    task: JoinHandle<()>,
    _stop: DropGuard,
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
                state: Mutex::new(State {
                    install: ModelInstall::new(InstallPhase::Checking, Vec::new()),
                    running: None,
                }),
            }),
            run: tokio::sync::Mutex::new(None),
        }
    }

    /// Tells `hook` each time a language model or a vision projector goes
    /// from downloading to ready (JAR-253). One hook: a second call is
    /// ignored.
    pub fn on_ready(&self, hook: Arc<dyn ModelReady>) {
        if self.shared.ready.set(hook).is_err() {
            tracing::warn!("the installer already has a hook for ready models");
        }
    }

    /// Reads what is installed (`checking`), then downloads what is missing
    /// (`running`), or reports every model `ready`. Returns once the run is
    /// started, not ended.
    pub async fn start(&self) {
        self.download().await;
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
        let token = CancellationToken::new();
        {
            let mut state = self.shared.state.lock();
            if state.running.is_some() || state.install.phase == InstallPhase::Ready {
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
        let task = tokio::spawn(Arc::clone(&self.shared).supervise(token.clone()));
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

impl Shared {
    fn publish(&self, install: &ModelInstall) {
        self.bus.publish(
            None,
            Event::ModelsState {
                install: install.clone(),
            },
        );
    }

    /// Changes the installation and publishes it, unless `token`'s run was
    /// paused meanwhile (checked under the lock the pause takes).
    fn update(&self, token: &CancellationToken, change: impl FnOnce(&mut ModelInstall)) -> bool {
        let mut state = self.state.lock();
        if token.is_cancelled() {
            return false;
        }
        self.apply(&mut state.install, change);
        true
    }

    /// Changes `install`, sums its bytes again and publishes it; called
    /// under the state's lock.
    fn apply(&self, install: &mut ModelInstall, change: impl FnOnce(&mut ModelInstall)) {
        change(install);
        install.recount();
        self.publish(install);
    }

    /// Runs the installation in a task of its own and reports a panic as a
    /// failure: the HUD never waits for a run that died.
    async fn supervise(self: Arc<Self>, token: CancellationToken) {
        let worker = tokio::spawn(Arc::clone(&self).run(token.clone()));
        if let Err(err) = worker.await {
            tracing::error!(error = %err, "the models' installation stopped");
            self.end(&token, |install| {
                install.error = Some("the installation stopped unexpectedly".to_owned());
            });
        }
    }

    /// Ends `token`'s run: `ready` when every model is, `failed` otherwise.
    fn end(&self, token: &CancellationToken, change: impl FnOnce(&mut ModelInstall)) {
        let mut state = self.state.lock();
        if token.is_cancelled() {
            return;
        }
        state.running = None;
        self.apply(&mut state.install, |install| {
            change(install);
            install.remaining_ms = None;
            install.phase = if install.error.is_none()
                && install
                    .items
                    .iter()
                    .all(|item| item.status == ModelItemStatus::Ready)
            {
                InstallPhase::Ready
            } else {
                InstallPhase::Failed
            };
        });
    }

    async fn run(self: Arc<Self>, token: CancellationToken) {
        if self.state.lock().install.items.is_empty() {
            let needed = tokio::select! {
                () = token.cancelled() => return,
                needed = self.store.needed() => needed,
            };
            match needed {
                Ok(needed) => {
                    let checked = self.update(&token, |install| {
                        install.items = needed.into_iter().map(item).collect();
                        install.phase = InstallPhase::Running;
                    });
                    if !checked {
                        return;
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "the models folder cannot be read");
                    self.end(&token, |install| install.error = Some(err.reason));
                    return;
                }
            }
        }
        let mut speed = Speed::new();
        let todo: Vec<usize> = self
            .state
            .lock()
            .install
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.status != ModelItemStatus::Ready)
            .map(|(n, _)| n)
            .collect();
        for n in todo {
            if !self.install_one(n, &token, &mut speed).await {
                return;
            }
        }
        self.end(&token, |_| {});
    }

    /// Installs item `n`, reporting its bytes every [`PROGRESS_TICK`].
    /// Returns `false` when the run was paused.
    async fn install_one(&self, n: usize, token: &CancellationToken, speed: &mut Speed) -> bool {
        let Some(model_id) = self
            .state
            .lock()
            .install
            .items
            .get(n)
            .map(|item| item.model_id.clone())
        else {
            return true;
        };
        if !self.update(token, |install| {
            if let Some(item) = install.items.get_mut(n) {
                item.status = ModelItemStatus::Downloading;
            }
        }) {
            return false;
        }
        let bytes = Arc::new(Bytes::default());
        let seen = Arc::clone(&bytes);
        let progress = move |now: InstallProgress| seen.saw(now);
        let install = self
            .store
            .install(&model_id, &progress, token.child_token());
        tokio::pin!(install);
        let mut ticks = tokio::time::interval(PROGRESS_TICK);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        ticks.reset();
        let outcome = loop {
            tokio::select! {
                outcome = &mut install => break outcome,
                _ = ticks.tick() => {
                    let received = speed.received + bytes.received();
                    self.update(token, |install| {
                        bytes.write_to(install, n);
                        install.remaining_ms = speed.remaining_ms(received, left_to_receive(install));
                    });
                }
            }
        };
        speed.received += bytes.received();
        match outcome {
            // A fact about the disk, reported even when the run was paused
            // meanwhile (an archive unpacks whatever the token says).
            Ok(InstallOutcome::Installed) => {
                self.mark_ready(n);
                !token.is_cancelled()
            }
            Ok(InstallOutcome::Stopped) => false,
            Err(err) => {
                tracing::warn!(model = %model_id, error = %err, "a model could not be installed");
                self.update(token, |install| {
                    bytes.write_to(install, n);
                    install.remaining_ms = None;
                    if let Some(item) = install.items.get_mut(n) {
                        item.status = ModelItemStatus::Failed { reason: err.reason };
                    }
                })
            }
        }
    }

    /// Reports item `n` installed, whatever run is under way, and tells the
    /// hook when it is the language model or its vision projector.
    fn mark_ready(&self, n: usize) {
        let told = {
            let mut state = self.state.lock();
            self.apply(&mut state.install, |install| {
                install.remaining_ms = None;
                if let Some(item) = install.items.get_mut(n) {
                    item.status = ModelItemStatus::Ready;
                    item.done_bytes = item.total_bytes;
                }
            });
            language_ready(&state.install, n)
        };
        if let (Some(hook), Some((model_id, part, ready))) = (self.ready.get(), told) {
            hook.ready(&model_id, part, &ready);
        }
    }
}

/// Item `n`'s id and part, and the ids of every language and vision model
/// that is ready, when `n` is one of those; else `None`.
fn language_ready(install: &ModelInstall, n: usize) -> Option<(String, ModelPart, Vec<String>)> {
    let of_language = |part: ModelPart| matches!(part, ModelPart::Language | ModelPart::Vision);
    let item = install.items.get(n).filter(|item| of_language(item.part))?;
    let ready = install
        .items
        .iter()
        .filter(|item| of_language(item.part) && item.status == ModelItemStatus::Ready)
        .map(|item| item.model_id.clone())
        .collect();
    Some((item.model_id.clone(), item.part, ready))
}

/// What the store last reported of the model being installed; `None`
/// before its first report.
#[derive(Default)]
struct Bytes(Mutex<Option<InstallProgress>>);

impl Bytes {
    fn saw(&self, now: InstallProgress) {
        *self.0.lock() = Some(now);
    }

    /// Bytes received from the network for this model in this run.
    fn received(&self) -> u64 {
        self.0.lock().map_or(0, |now| now.received)
    }

    /// Sets item `n`'s bytes to the latest report, if any.
    fn write_to(&self, install: &mut ModelInstall, n: usize) {
        if let (Some(item), Some(now)) = (install.items.get_mut(n), *self.0.lock()) {
            item.done_bytes = now.on_disk.min(item.total_bytes);
        }
    }
}

/// Bytes still to receive in this run: the models waiting or downloading,
/// not those that failed (tried again only on request).
fn left_to_receive(install: &ModelInstall) -> u64 {
    install
        .items
        .iter()
        .filter(|item| {
            matches!(
                item.status,
                ModelItemStatus::Waiting | ModelItemStatus::Downloading
            )
        })
        .map(|item| item.total_bytes.saturating_sub(item.done_bytes))
        .sum()
}

/// The item of a model found by the store.
fn item(model: NeededModel) -> ModelItem {
    ModelItem {
        model_id: model.model_id,
        part: model.part,
        lang: model.lang,
        status: if model.installed {
            ModelItemStatus::Ready
        } else {
            ModelItemStatus::Waiting
        },
        done_bytes: if model.installed { model.size } else { 0 },
        total_bytes: model.size,
    }
}

/// The speed of a run: bytes received since it started, over its time.
/// The bytes a model already had on disk (a resume) took no time: they
/// are not counted.
struct Speed {
    started: Instant,
    /// Bytes received by the models this run already went through.
    received: u64,
}

impl Speed {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            received: 0,
        }
    }

    /// Time to receive `left` bytes, `received` having taken this run's
    /// time so far; `None` before any byte was received.
    fn remaining_ms(&self, received: u64, left: u64) -> Option<u64> {
        if received == 0 {
            return None;
        }
        let elapsed = self.started.elapsed().as_millis();
        u64::try_from(u128::from(left) * elapsed / u128::from(received)).ok()
    }
}
