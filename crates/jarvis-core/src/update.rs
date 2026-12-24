//! The update of Jarvis (spec §6.8, EF-17, ADR-0066): at start, then
//! every [`CHECK_EVERY`] while `autoUpdateCheck` is on, the [`Updater`] is
//! asked for a newer version, which downloads in the background and is
//! verified. It is installed when Jarvis quits, or at once when the user asks
//! (`update.install`), and then only between two turns: the install waits for
//! the running turn to end, and new ones are refused until it is done. The
//! end of Jarvis waits for an install under way.
//! `update.state` tells the HUD where it stands, and the notes of the version
//! just installed show once, at its first start.
//!
//! A build that cannot update itself (no update key) says `unavailable`
//! once and is left alone; a failed check or download says `failed` and is
//! tried again at the next check.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::future::BoxFuture;
use jarvis_protocol::{
    AvailableUpdate, Command, CommandOutcome, DownloadOutcome, Event, UpdateChannel, UpdateNotes,
    UpdateState, Updater, UpdaterError,
};
use parking_lot::Mutex;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::clock::Clock;
use crate::events::EventBus;
use crate::telemetry::TELEMETRY_TICK;

/// Time between two checks (§6.8): 6 hours, a check also running at start.
pub const CHECK_EVERY: Duration = Duration::from_hours(6);

/// Time between two progress reports of a download, as the models' (1 s).
pub const PROGRESS_TICK: Duration = TELEMETRY_TICK;

/// The turns, as the update needs them (implemented by the orchestrator).
#[async_trait]
pub trait Turns: Send + Sync {
    /// Runs `work` if no turn is running, refusing every new turn until it
    /// ends, and says `true`; says `false`, without running it, when a
    /// turn is running.
    async fn between_turns(&self, work: BoxFuture<'_, ()>) -> bool;
}

/// Reads whether the automatic check is on (`autoUpdateCheck`), each time.
pub type AutoCheck = Arc<dyn Fn() -> bool + Send + Sync>;

/// Reads the channel in use (`updateChannel`), each time, so a change in the
/// settings applies to the next check.
pub type Channel = Arc<dyn Fn() -> UpdateChannel + Send + Sync>;

/// What is done before Jarvis is replaced: the sessions, the memory and the
/// settings still being written are written.
pub type BeforeExit = Arc<dyn Fn() -> BoxFuture<'static, ()> + Send + Sync>;

/// What the update drives and reads, given by the application.
pub struct UpdatePorts {
    /// The update mechanism of the build.
    pub updater: Arc<dyn Updater>,
    /// The notes kept for the first start of a new version.
    pub notes: Arc<dyn UpdateNotes>,
    /// The running turn, which no install may cut.
    pub turns: Arc<dyn Turns>,
    /// The wall clock, for the time of the last check.
    pub clock: Arc<dyn Clock>,
    /// Whether the automatic check is on.
    pub auto_check: AutoCheck,
    /// Which releases are followed.
    pub channel: Channel,
    /// Done before an install the user asked for.
    pub before_exit: BeforeExit,
}

impl std::fmt::Debug for UpdatePorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdatePorts").finish_non_exhaustive()
    }
}

/// Checks for, downloads and installs the updates of Jarvis, and reports it
/// on the bus.
pub struct UpdateManager {
    shared: Arc<Shared>,
    /// Stops the periodic check when the manager drops.
    _stop: DropGuard,
    /// The periodic check, once started.
    periodic: Mutex<Option<JoinHandle<()>>>,
}

struct Shared {
    bus: EventBus,
    ports: UpdatePorts,
    stop: CancellationToken,
    inner: Mutex<Inner>,
    /// Held while the package installs, so the end of Jarvis waits for it;
    /// `true` once installed, so it installs once.
    installed: tokio::sync::Mutex<bool>,
}

/// Where the update work stands: one at a time, so a check cannot start while
/// a version waits or installs, and an install needs a version downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Nothing under way and nothing downloaded.
    Idle,
    /// A check or a download is under way.
    Busy,
    /// A version is downloaded and verified: ready to install.
    Ready,
    /// An install is waiting for the turn to end, or running; the version
    /// stays downloaded.
    Installing,
}

impl Phase {
    /// A version is downloaded and verified, installing or not.
    const fn downloaded(self) -> bool {
        matches!(self, Self::Ready | Self::Installing)
    }
}

/// What the manager knows now; changed under the lock that publishes it, so
/// the events leave in the order of the changes.
struct Inner {
    state: UpdateState,
    phase: Phase,
    /// Why this build cannot update itself, once known.
    unavailable: Option<String>,
}

impl std::fmt::Debug for UpdateManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateManager")
            .field("state", &self.shared.inner.lock().state)
            .finish_non_exhaustive()
    }
}

impl UpdateManager {
    /// The updates of `ports`, reported on `bus`. Nothing is asked before
    /// [`start`](Self::start).
    #[must_use]
    pub fn new(bus: EventBus, ports: UpdatePorts) -> Self {
        let stop = CancellationToken::new();
        let shared = Arc::new(Shared {
            bus,
            ports,
            stop: stop.clone(),
            inner: Mutex::new(Inner {
                state: UpdateState::UpToDate {
                    checked_at_ms: None,
                },
                phase: Phase::Idle,
                unavailable: None,
            }),
            installed: tokio::sync::Mutex::new(false),
        });
        Self {
            shared,
            _stop: stop.drop_guard(),
            periodic: Mutex::new(None),
        }
    }

    /// Shows the notes of the version just installed, if this start follows
    /// an update, then checks now and every [`CHECK_EVERY`] while the
    /// setting is on. Returns once the notes are read (on the blocking pool,
    /// out of every lock); the checks run on their own task.
    pub async fn start(&self) {
        if self.periodic.lock().is_some() {
            return;
        }
        self.shared.announce_installed().await;
        let mut periodic = self.periodic.lock();
        if periodic.is_none() {
            *periodic = Some(tokio::spawn(Arc::clone(&self.shared).periodic()));
        }
    }

    /// The update now.
    #[must_use]
    pub fn state(&self) -> UpdateState {
        self.shared.inner.lock().state.clone()
    }

    /// Handles `update.check` and `update.install`; gives any other command
    /// back. Both return at once: the state follows on the bus.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the update's.
    pub fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        match command {
            Command::UpdateCheck => {
                tokio::spawn(Arc::clone(&self.shared).check_now());
            }
            Command::UpdateInstall => {
                tokio::spawn(Arc::clone(&self.shared).install_when_idle());
            }
            other => return Err(other),
        }
        Ok(CommandOutcome::Accepted)
    }

    /// Jarvis is quitting: said before the rest of its end. No check any
    /// more, an install waiting for a turn is left to
    /// [`install_on_exit`](Self::install_on_exit), and one under way restarts
    /// nothing.
    pub fn quitting(&self) {
        self.shared.stop.cancel();
    }

    /// At the end of Jarvis, with no turn running and the writes flushed:
    /// installs the version downloaded, if any, without restarting, so it
    /// runs at the next launch. An install under way is waited for, and
    /// restarts nothing. On Windows the installer takes over.
    pub async fn install_on_exit(&self) {
        self.quitting();
        if !self.shared.inner.lock().phase.downloaded() {
            return;
        }
        if let Err(err) = self.shared.install_once().await {
            tracing::warn!(error = %err, "the update could not be installed at exit");
        }
    }
}

impl Shared {
    /// Changes the state and publishes it.
    fn set(&self, state: UpdateState) {
        let mut inner = self.inner.lock();
        self.set_locked(&mut inner, state);
    }

    fn set_locked(&self, inner: &mut Inner, state: UpdateState) {
        inner.state = state.clone();
        self.bus.publish(None, Event::UpdateState { state });
    }

    /// `installed`, once, when the notes kept belong to the running version.
    /// The file is read on the blocking pool, out of every lock.
    async fn announce_installed(&self) {
        let version = self.ports.updater.current_version();
        let notes = Arc::clone(&self.ports.notes);
        let running = version.clone();
        match tokio::task::spawn_blocking(move || notes.take(&running)).await {
            Ok(Ok(Some(notes))) => self.set(UpdateState::Installed { version, notes }),
            Ok(Ok(None)) => {}
            Ok(Err(reason)) => tracing::warn!(%reason, "the release notes could not be read"),
            Err(error) => tracing::warn!(%error, "the release notes task failed"),
        }
    }

    /// The check at start, then one every [`CHECK_EVERY`], while the setting
    /// is on and the build can update itself.
    async fn periodic(self: Arc<Self>) {
        loop {
            if (self.ports.auto_check)() {
                self.cycle().await;
            }
            if self.inner.lock().unavailable.is_some() {
                return;
            }
            tokio::select! {
                () = tokio::time::sleep(CHECK_EVERY) => {}
                () = self.stop.cancelled() => return,
            }
        }
    }

    /// `update.check`: a check now, whatever the setting says.
    async fn check_now(self: Arc<Self>) {
        let unavailable = self.inner.lock().unavailable.clone();
        match unavailable {
            Some(reason) => self.set(UpdateState::Unavailable { reason }),
            None => self.cycle().await,
        }
    }

    /// One check, and the download of what it finds. Nothing starts while
    /// another is under way or a version is already downloaded.
    async fn cycle(&self) {
        {
            let mut inner = self.inner.lock();
            if inner.phase != Phase::Idle {
                return;
            }
            inner.phase = Phase::Busy;
            self.set_locked(&mut inner, UpdateState::Checking);
        }
        let result = self.fetch().await;
        let mut inner = self.inner.lock();
        inner.phase = Phase::Idle;
        let state = match result {
            Ok(Fetched::UpToDate) => UpdateState::UpToDate {
                checked_at_ms: Some(self.ports.clock.now()),
            },
            Ok(Fetched::Stopped) => UpdateState::UpToDate {
                checked_at_ms: None,
            },
            Ok(Fetched::Ready(update, size_bytes)) => {
                inner.phase = Phase::Ready;
                UpdateState::Ready {
                    version: update.version,
                    notes: update.notes,
                    size_bytes: size_bytes.map(jarvis_protocol::Bytes::new),
                }
            }
            Err(UpdaterError::Unavailable(reason)) => {
                tracing::info!(%reason, "the updates are unavailable");
                inner.unavailable = Some(reason.clone());
                UpdateState::Unavailable { reason }
            }
            Err(UpdaterError::Failed(reason)) => {
                tracing::warn!(%reason, "the update check failed");
                UpdateState::Failed { reason }
            }
        };
        self.set_locked(&mut inner, state);
    }

    /// Asks for a newer version and downloads it, reporting the progress at
    /// most once per [`PROGRESS_TICK`].
    async fn fetch(&self) -> Result<Fetched, UpdaterError> {
        let updater = &self.ports.updater;
        let Some(update) = updater.check((self.ports.channel)()).await? else {
            return Ok(Fetched::UpToDate);
        };
        self.set(UpdateState::Downloading {
            version: update.version.clone(),
            done_bytes: jarvis_protocol::Bytes::new(0),
            total_bytes: None,
        });
        let last = Mutex::new(Instant::now());
        let size = Mutex::new(None);
        let progress = |done_bytes: u64, total_bytes: Option<u64>| {
            if total_bytes.is_some() {
                *size.lock() = total_bytes;
            }
            let mut last = last.lock();
            if last.elapsed() >= PROGRESS_TICK || Some(done_bytes) == total_bytes {
                *last = Instant::now();
                self.set(UpdateState::Downloading {
                    version: update.version.clone(),
                    done_bytes: jarvis_protocol::Bytes::new(done_bytes),
                    total_bytes: total_bytes.map(jarvis_protocol::Bytes::new),
                });
            }
        };
        match updater.download(&progress, self.stop.child_token()).await? {
            DownloadOutcome::Stopped => Ok(Fetched::Stopped),
            DownloadOutcome::Done => {
                let notes = Arc::clone(&self.ports.notes);
                let (version, text) = (update.version.clone(), update.notes.clone());
                match tokio::task::spawn_blocking(move || notes.keep(&version, &text)).await {
                    Ok(Ok(())) => {}
                    Ok(Err(reason)) => {
                        tracing::warn!(%reason, "the release notes could not be kept");
                    }
                    Err(error) => tracing::warn!(%error, "the release notes task failed"),
                }
                Ok(Fetched::Ready(update, *size.lock()))
            }
        }
    }

    /// Installs the package unless it already is: says whether this call did.
    async fn install_once(&self) -> Result<bool, UpdaterError> {
        let mut installed = self.installed.lock().await;
        if *installed {
            return Ok(false);
        }
        self.ports.updater.install().await?;
        *installed = true;
        Ok(true)
    }

    /// `update.install`: installs the downloaded version and restarts, as
    /// soon as no turn runs. A turn running now ends first; a new one is
    /// refused while the install flushes and runs.
    async fn install_when_idle(self: Arc<Self>) {
        {
            let mut inner = self.inner.lock();
            if inner.phase != Phase::Ready {
                return;
            }
            inner.phase = Phase::Installing;
        }
        let result = loop {
            // Subscribed before the turn is looked at, so its end is not missed.
            let mut events = self.bus.subscribe();
            let mut result = None;
            let work: BoxFuture<'_, ()> = Box::pin(async {
                (self.ports.before_exit)().await;
                // Looked at after the flush, which a quit can overtake: no
                // install starts in the middle of the end of Jarvis, where
                // `install_on_exit` does it.
                if self.stop.is_cancelled() {
                    return;
                }
                let installed = self.install_once().await;
                // Not once Jarvis is quitting: the user closed it.
                if matches!(installed, Ok(true)) && !self.stop.is_cancelled() {
                    self.ports.updater.restart();
                }
                result = Some(installed);
            });
            if self.ports.turns.between_turns(work).await {
                break result;
            }
            if !self.turn_ended(&mut events).await {
                break None;
            }
        };
        if let Some(Err(err)) = &result {
            tracing::warn!(error = %err, "the update could not be installed");
        }
        let mut inner = self.inner.lock();
        // The version stays downloaded unless its install failed.
        inner.phase = Phase::Ready;
        if let Some(Err(err)) = result {
            // Downloaded again at the next check.
            inner.phase = Phase::Idle;
            self.set_locked(
                &mut inner,
                UpdateState::Failed {
                    reason: err.to_string(),
                },
            );
        }
    }

    /// Waits for a turn to end; `false` when Jarvis is stopping.
    async fn turn_ended(
        &self,
        events: &mut tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    ) -> bool {
        loop {
            tokio::select! {
                () = self.stop.cancelled() => return false,
                received = events.recv() => match received {
                    Ok(envelope) if matches!(envelope.event, Event::TurnEnded { .. }) => return true,
                    // A missed event may have been the end: look again.
                    Err(RecvError::Lagged(_)) => return true,
                    Err(RecvError::Closed) => return false,
                    Ok(_) => {}
                },
            }
        }
    }
}

/// What a check and its download found.
enum Fetched {
    UpToDate,
    Stopped,
    Ready(AvailableUpdate, Option<u64>),
}
