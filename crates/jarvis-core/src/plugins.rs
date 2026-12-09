//! [`PluginHost`]: the built-in plugins' lifecycle (spec §6.4, EF-10,
//! EF-11): enabled and disabled without restart, a crashed plugin restarted
//! three times then given up with a notice, their state published as
//! `plugin.state` and listed by `plugin.list`.
//!
//! The application reads the manifests and skills and gives them
//! ([`BuiltinPlugin`]): the core reads no file (ADR-0023). A plugin's engine
//! side goes through the [`Engine`] (its tools to the [`ToolRegistry`], its
//! policies to the permission gate, its skills to the loop).

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use futures::future;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Engine, Event, Lang, NoticeLevel, PluginEngineSpec,
    PluginId, PluginInfo, PluginManifest, PluginPermission, PluginState, PluginStore,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::events::{Delivery, EventBus};

mod notices;
mod offer;
mod popups;
mod registry;
mod relaunch;
mod restarts;
mod texts;

pub use registry::{PLUGIN_NOTICES_KEPT, ToolRegistry};

use notices::NoticeRelay;
pub use notices::VoiceOutput;
use offer::Offer;
use restarts::{AfterCrash, CALM, Restarts};

/// The longest a plugin's start may take, its servers' initialization and
/// tool lists included; past it, the start counts as a crash. Proposed in
/// JAR-7: the 30 s a tool call gets (§6.2), to confirm.
pub const PLUGIN_START_LIMIT: Duration = Duration::from_secs(30);

/// A plugin of the build, as the application read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltinPlugin {
    /// Its manifest: surfaces and rights.
    pub manifest: PluginManifest,
    /// What it brings to the engine, `None` for a plugin with no `[engine]`.
    pub engine: Option<PluginEngineSpec>,
    /// Whether the user has it on: their recorded choice, else the
    /// manifest's `defaultEnabled`.
    pub enabled: bool,
}

/// One plugin's place in the host.
struct Entry {
    plugin: Arc<BuiltinPlugin>,
    state: PluginState,
    restarts: Restarts,
    /// When the user turned it on again after it was given up.
    relaunched: Option<tokio::time::Instant>,
    /// Its running task, which starts and watches it, while it is enabled.
    run: Option<(CancellationToken, JoinHandle<()>)>,
}

/// What the host and its tasks share.
struct Inner {
    engine: Arc<dyn Engine>,
    registry: Arc<ToolRegistry>,
    bus: EventBus,
    store: Arc<dyn PluginStore>,
    /// Language of the notices: the answers' language (EF-03).
    language: Lang,
    voice_output: VoiceOutput,
    /// The plugin whose notice asks whether to restart it.
    offer: Offer,
    plugins: Mutex<BTreeMap<PluginId, Entry>>,
    /// The notice relay's task, from [`PluginHost::start`] to
    /// [`PluginHost::shutdown`].
    relay: Mutex<Option<JoinHandle<()>>>,
    /// Held by `plugin.enable` and `plugin.disable` from check to end, so
    /// two of them on one plugin never overlap.
    changes: tokio::sync::Mutex<()>,
}

/// Hosts the built-in plugins.
#[derive(Clone)]
pub struct PluginHost {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for PluginHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginHost").finish_non_exhaustive()
    }
}

impl PluginHost {
    /// A host for `plugins`, none started yet: [`start`](Self::start) does.
    /// `registry` is the engine's tool executor, watched for crashes.
    pub fn new(
        engine: Arc<dyn Engine>,
        registry: Arc<ToolRegistry>,
        bus: EventBus,
        store: Arc<dyn PluginStore>,
        language: Lang,
        voice_output: VoiceOutput,
        plugins: Vec<BuiltinPlugin>,
    ) -> Self {
        let plugins = plugins
            .into_iter()
            .map(|plugin| {
                let entry = Entry {
                    plugin: Arc::new(plugin),
                    state: PluginState::Disabled,
                    restarts: Restarts::default(),
                    relaunched: None,
                    run: None,
                };
                (entry.plugin.manifest.plugin.id.clone(), entry)
            })
            .collect();
        Self {
            inner: Arc::new(Inner {
                engine,
                registry,
                bus,
                store,
                language,
                voice_output,
                offer: Offer::default(),
                plugins: Mutex::new(plugins),
                relay: Mutex::new(None),
                changes: tokio::sync::Mutex::new(()),
            }),
        }
    }

    /// Relays the plugins' notices, then starts the enabled plugins, each on
    /// its own: one that fails never holds up the others. Returns at once.
    pub fn start(&self) {
        let allowed: HashSet<PluginId> = {
            let plugins = self.inner.plugins.lock();
            plugins
                .iter()
                .filter(|(_, entry)| {
                    entry
                        .plugin
                        .manifest
                        .plugin
                        .permissions
                        .contains(&PluginPermission::Notify)
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        if let Some(received) = self.inner.engine.take_notices() {
            let relay = NoticeRelay::new(
                self.inner.bus.clone(),
                allowed,
                Arc::clone(&self.inner.voice_output),
            );
            *self.inner.relay.lock() = Some(tokio::spawn(relay.run(received)));
        }
        let mut plugins = self.inner.plugins.lock();
        for (id, entry) in plugins.iter_mut() {
            if entry.plugin.enabled && entry.run.is_none() {
                launch(&self.inner, id, entry);
            }
        }
    }

    /// Every plugin with its state (`plugin.list`, EF-11).
    #[must_use]
    pub fn list(&self) -> Vec<PluginInfo> {
        self.inner
            .plugins
            .lock()
            .values()
            .map(|entry| PluginInfo {
                manifest: entry.plugin.manifest.clone(),
                state: entry.state.clone(),
            })
            .collect()
    }

    /// Turns `plugin_id` on and starts it (`plugin.enable`, EF-10). Returns
    /// once it is starting; `plugin.state` says the rest. A plugin given up
    /// after its crashes starts again with its restarts counted anew.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] when no plugin has this id.
    pub async fn enable(&self, plugin_id: &PluginId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        {
            let mut plugins = self.inner.plugins.lock();
            let entry = plugins
                .get_mut(plugin_id)
                .ok_or_else(|| unknown(plugin_id))?;
            if entry.run.is_some() {
                return Ok(());
            }
            entry.restarts = Restarts::default();
            entry.relaunched =
                matches!(entry.state, PluginState::Failed { .. }).then(tokio::time::Instant::now);
            self.inner.offer.withdraw(&self.inner.bus, plugin_id);
            launch(&self.inner, plugin_id, entry);
        }
        self.record(plugin_id, true).await;
        Ok(())
    }

    /// Stops `plugin_id` and turns it off (`plugin.disable`, EF-10): its
    /// tools, skills and servers are gone when this returns.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] when no plugin has this id.
    pub async fn disable(&self, plugin_id: &PluginId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        let run = {
            let mut plugins = self.inner.plugins.lock();
            let entry = plugins
                .get_mut(plugin_id)
                .ok_or_else(|| unknown(plugin_id))?;
            self.inner.offer.withdraw(&self.inner.bus, plugin_id);
            take_run(entry)
        };
        stop(&self.inner, plugin_id, run).await;
        set_state(&self.inner, plugin_id, PluginState::Disabled);
        self.record(plugin_id, false).await;
        Ok(())
    }

    /// Stops every plugin and the notice relay, as Jarvis exits; the
    /// choices recorded stay as they are. Their servers are gone when this
    /// returns.
    pub async fn shutdown(&self) {
        let _changing = self.inner.changes.lock().await;
        if let Some(relay) = self.inner.relay.lock().take() {
            relay.abort();
        }
        let runs: Vec<(PluginId, Option<JoinHandle<()>>)> = self
            .inner
            .plugins
            .lock()
            .iter_mut()
            .filter(|(_, entry)| entry.run.is_some())
            .map(|(id, entry)| (id.clone(), take_run(entry)))
            .collect();
        future::join_all(
            runs.into_iter()
                .map(|(id, run)| async move { stop(&self.inner, &id, run).await }),
        )
        .await;
    }

    /// Handles `plugin.list`, `plugin.enable` and `plugin.disable`; gives
    /// any other command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the host's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let done = |result: Result<(), CommandError>| match result {
            Ok(()) => CommandOutcome::Accepted,
            Err(error) => CommandOutcome::Rejected { error },
        };
        Ok(match command {
            Command::PluginList => CommandOutcome::Plugins {
                plugins: self.list(),
            },
            Command::PluginEnable { plugin_id } => done(self.enable(&plugin_id).await),
            Command::PluginDisable { plugin_id } => done(self.disable(&plugin_id).await),
            other => return Err(other),
        })
    }

    /// Records the user's choice, off the async threads (blocking file I/O).
    /// A failure leaves the choice in use for this session and shows a
    /// notice.
    async fn record(&self, plugin_id: &PluginId, enabled: bool) {
        let store = Arc::clone(&self.inner.store);
        let id = plugin_id.clone();
        let saved = tokio::task::spawn_blocking(move || store.save_enabled(&id, enabled)).await;
        let failed = match saved {
            Ok(Ok(())) => return,
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        tracing::warn!(plugin_id = %plugin_id, error = %failed, "plugin choice not recorded");
        self.inner.bus.notify(
            NoticeLevel::Warning,
            texts::not_recorded(self.inner.language, &name(&self.inner, plugin_id)),
            Delivery::Shown,
        );
    }
}

fn unknown(plugin_id: &PluginId) -> CommandError {
    CommandError::UnknownPlugin {
        plugin_id: plugin_id.clone(),
    }
}

/// The plugin's name, as the user knows it.
fn name(inner: &Inner, plugin_id: &PluginId) -> String {
    inner.plugins.lock().get(plugin_id).map_or_else(
        || plugin_id.to_string(),
        |entry| entry.plugin.manifest.plugin.name.clone(),
    )
}

/// Starts `entry`'s task, which starts the plugin and watches it.
fn launch(inner: &Arc<Inner>, plugin_id: &PluginId, entry: &mut Entry) {
    let cancel = CancellationToken::new();
    publish_state(&inner.bus, plugin_id, entry, PluginState::Starting);
    let task = tokio::spawn(supervise(
        Arc::clone(inner),
        Arc::clone(&entry.plugin),
        cancel.clone(),
    ));
    entry.run = Some((cancel, task));
}

/// Runs `plugin`'s task and owes its end: a task that panics would leave
/// the plugin `starting` or `running` for good, so it is given up instead.
async fn supervise(inner: Arc<Inner>, plugin: Arc<BuiltinPlugin>, cancel: CancellationToken) {
    let id = plugin.manifest.plugin.id.clone();
    let task = tokio::spawn(run(Arc::clone(&inner), plugin, cancel.clone()));
    // A cancelled `disable` drops this task, not `run`: `cancel` ends it.
    match task.await {
        Err(err) if err.is_panic() => {
            tracing::error!(plugin_id = %id, "plugin task panicked");
            inner.engine.unregister(&id).await;
            give_up(
                &inner,
                &id,
                &cancel,
                "Jarvis's plugin task failed".to_owned(),
            );
        }
        Ok(()) | Err(_) => {}
    }
}

/// Takes `entry`'s task and cancels it, under the host's lock: a task that
/// sees its token cancelled knows it no longer owns the plugin.
fn take_run(entry: &mut Entry) -> Option<JoinHandle<()>> {
    entry.run.take().map(|(cancel, task)| {
        cancel.cancel();
        task
    })
}

/// Waits for a cancelled task, then stops the plugin's servers.
async fn stop(inner: &Inner, plugin_id: &PluginId, run: Option<JoinHandle<()>>) {
    if let Some(task) = run
        && let Err(err) = task.await
    {
        tracing::warn!(plugin_id = %plugin_id, error = %err, "plugin task ended badly");
    }
    inner.engine.unregister(plugin_id).await;
}

/// Sets and publishes `plugin_id`'s state, under the lock that changes it,
/// so clients get the states in order.
fn set_state(inner: &Inner, plugin_id: &PluginId, state: PluginState) {
    if let Some(entry) = inner.plugins.lock().get_mut(plugin_id) {
        publish_state(&inner.bus, plugin_id, entry, state);
    }
}

/// Sets `entry`'s state and publishes it; the caller holds the host's lock.
fn publish_state(bus: &EventBus, plugin_id: &PluginId, entry: &mut Entry, state: PluginState) {
    entry.state = state.clone();
    bus.publish(
        None,
        Event::PluginState {
            plugin_id: plugin_id.clone(),
            state,
        },
    );
}

/// Starts `plugin` and watches it until `cancel` fires: a crash, or a
/// start that fails, restarts it up to three times, then gives it up with a
/// notice (§6.4).
async fn run(inner: Arc<Inner>, plugin: Arc<BuiltinPlugin>, cancel: CancellationToken) {
    let id = plugin.manifest.plugin.id.clone();
    let Some(spec) = plugin.engine.as_ref() else {
        // Nothing to start: a widget, a theme.
        set_state(&inner, &id, PluginState::Running);
        return;
    };
    // Said once per start of the host's watch: the activity shows the
    // technical name of these (JAR-238).
    for tool in spec.tools.iter().filter(|tool| tool.label.is_none()) {
        tracing::warn!(plugin_id = %id, tool = %tool.name, "the tool declares no label");
    }
    loop {
        let started = tokio::select! {
            () = cancel.cancelled() => return,
            started = tokio::time::timeout(PLUGIN_START_LIMIT, inner.engine.register(spec.clone())) => started,
        };
        let reason = match started {
            Ok(Ok(())) => {
                with_restarts(&inner, &id, |restarts| {
                    restarts.started(tokio::time::Instant::now());
                });
                set_state(&inner, &id, PluginState::Running);
                tracing::info!(plugin_id = %id, "plugin running");
                let stopped = tokio::select! {
                    () = cancel.cancelled() => return,
                    stopped = inner.registry.stopped(&id) => stopped,
                };
                // `None`: unregistered by someone else; the host's own
                // `disable` cancels first.
                let Some(exit) = stopped else { return };
                tracing::warn!(plugin_id = %id, status = %exit.status, "plugin crashed");
                inner.engine.unregister(&id).await;
                exit.last_error_line.unwrap_or(exit.status)
            }
            Ok(Err(err)) => {
                tracing::warn!(plugin_id = %id, error = %err, "plugin did not start");
                err.to_string()
            }
            Err(_elapsed) => {
                tracing::warn!(plugin_id = %id, limit_s = PLUGIN_START_LIMIT.as_secs(), "plugin start took too long");
                inner.engine.unregister(&id).await;
                format!("did not start within {} s", PLUGIN_START_LIMIT.as_secs())
            }
        };
        if cancel.is_cancelled() {
            return;
        }
        let after = with_restarts(&inner, &id, |restarts| {
            restarts.crashed(tokio::time::Instant::now())
        });
        match after.unwrap_or(AfterCrash::GiveUp) {
            AfterCrash::Restart(attempt) => {
                set_state(&inner, &id, PluginState::Restarting { attempt });
            }
            AfterCrash::GiveUp => {
                give_up(&inner, &id, &cancel, reason);
                return;
            }
        }
    }
}

/// Changes `plugin_id`'s restart count under the host's lock, and gives
/// back what `change` returns; `None` for a plugin the host does not know.
fn with_restarts<R>(
    inner: &Inner,
    plugin_id: &PluginId,
    change: impl FnOnce(&mut Restarts) -> R,
) -> Option<R> {
    inner
        .plugins
        .lock()
        .get_mut(plugin_id)
        .map(|entry| change(&mut entry.restarts))
}

/// Leaves the plugin stopped after its restarts, and tells the user: said
/// aloud during a conversation when the answers are, else only shown
/// (JAR-176). The notice asks whether to restart it, unless the user just
/// did and it failed again within [`CALM`]. Nothing when the user disabled
/// it meanwhile: a plugin just turned off is not reported as broken.
fn give_up(inner: &Inner, plugin_id: &PluginId, cancel: &CancellationToken, reason: String) {
    // Read before the host's lock: they take locks of their own.
    let delivery = inner.offer.delivery(|| (inner.voice_output)());
    let mut plugins = inner.plugins.lock();
    let Some(entry) = plugins.get_mut(plugin_id) else {
        return;
    };
    // `disable` and `shutdown` cancel the task under this lock.
    if cancel.is_cancelled() {
        return;
    }
    tracing::warn!(plugin_id = %plugin_id, "plugin given up after its restarts");
    // Its task ends here: the plugin no longer runs. `enable` starts it
    // again.
    entry.run = None;
    let again = entry
        .relaunched
        .take()
        .is_some_and(|at| at.elapsed() < CALM);
    publish_state(&inner.bus, plugin_id, entry, PluginState::Failed { reason });
    // Still under the lock: an `enable` that follows finds the question.
    let asked = (plugin_id, entry.plugin.manifest.plugin.name.as_str());
    inner
        .offer
        .announce(&inner.bus, inner.language, delivery, asked, again);
}
