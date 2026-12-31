//! Starting a plugin, watching it, and giving it up after its crashes
//! (spec §6.4): a crash or a failed start restarts it three times, then it
//! is given up with a notice.

use std::sync::Arc;

use jarvis_protocol::{EngineError, Event, PluginEngineSpec, PluginId, PluginState, SettingDecl};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::builtin::BuiltinPlugin;
use super::restarts::{AfterCrash, CALM, PLUGIN_START_LIMIT, Restarts};
use super::settings;
use super::state::{Entry, Inner};
use crate::home::HomeDecl;

/// Starts `entry`'s task, which starts the plugin and watches it.
pub(super) fn launch(inner: &Arc<Inner>, plugin_id: &PluginId, entry: &mut Entry) {
    let cancel = CancellationToken::new();
    publish_state(inner, plugin_id, entry, PluginState::Starting);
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
pub(super) fn take_run(entry: &mut Entry) -> Option<JoinHandle<()>> {
    entry.run.take().map(|(cancel, task)| {
        cancel.cancel();
        task
    })
}

/// Waits for a cancelled task, then stops the plugin's servers.
pub(super) async fn stop(inner: &Inner, plugin_id: &PluginId, run: Option<JoinHandle<()>>) {
    if let Some(task) = run
        && let Err(err) = task.await
    {
        tracing::warn!(plugin_id = %plugin_id, error = %err, "plugin task ended badly");
    }
    inner.engine.unregister(plugin_id).await;
}

/// Sets and publishes `plugin_id`'s state, under the lock that changes it,
/// so clients get the states in order.
pub(super) fn set_state(inner: &Inner, plugin_id: &PluginId, state: PluginState) {
    if let Some(entry) = inner.plugins.lock().get_mut(plugin_id) {
        publish_state(inner, plugin_id, entry, state);
    }
}

/// Sets `entry`'s state, publishes it on the bus and wakes waiters; the
/// caller holds the host's lock.
fn publish_state(inner: &Inner, plugin_id: &PluginId, entry: &mut Entry, state: PluginState) {
    match state {
        // A new run: what the last one pushed goes.
        PluginState::Starting | PluginState::Restarting { .. } => {
            inner
                .home
                .open(plugin_id, HomeDecl::plugin(&entry.plugin.manifest));
        }
        PluginState::NeedsSettings | PluginState::Failed { .. } | PluginState::Disabled => {
            inner.home.close(plugin_id);
        }
        PluginState::Running => {}
    }
    entry.state = state.clone();
    inner.bus.publish(
        None,
        Event::PluginState {
            plugin_id: plugin_id.clone(),
            state,
        },
    );
    inner.state_changed.notify_waiters();
}

/// Starts `plugin` and watches it until `cancel` fires: a crash, or a
/// start that fails, restarts it up to three times, then gives it up with a
/// notice (§6.4).
async fn run(inner: Arc<Inner>, plugin: Arc<BuiltinPlugin>, cancel: CancellationToken) {
    let id = plugin.manifest.plugin.id.clone();
    let Some(spec) = plugin.engine.as_ref() else {
        // Nothing to start: no MCP server.
        set_state(&inner, &id, PluginState::Running);
        return;
    };
    // Said once per start of the host's watch: the activity shows the
    // technical name of these.
    for tool in spec.tools.iter().filter(|tool| tool.label.is_none()) {
        tracing::warn!(plugin_id = %id, tool = %tool.name, "the tool declares no label");
    }
    loop {
        let started = tokio::select! {
            () = cancel.cancelled() => return,
            started = tokio::time::timeout(PLUGIN_START_LIMIT, start(&inner, &plugin.manifest.settings, spec)) => started,
        };
        let reason = match started {
            Ok(Err(StartError::Settings(reason))) => {
                tracing::warn!(plugin_id = %id, error = %reason, "plugin settings not read");
                format!("its settings cannot be read: {reason}")
            }
            Ok(Err(StartError::Engine(err))) => {
                tracing::warn!(plugin_id = %id, error = %err, "plugin did not start");
                err.to_string()
            }
            Ok(Ok(Started::NeedsSettings)) => {
                set_state(&inner, &id, PluginState::NeedsSettings);
                tracing::info!(plugin_id = %id, "plugin waits for its required settings");
                // Kept as the plugin's run: `configure` launches again only
                // a plugin that has one.
                cancel.cancelled().await;
                return;
            }
            Ok(Ok(Started::Registered)) => {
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

/// What a start came to.
enum Started {
    /// The engine registered the plugin.
    Registered,
    /// A required setting is empty: nothing was launched.
    NeedsSettings,
}

/// Why a start failed.
enum StartError {
    /// The plugin's settings cannot be read.
    Settings(String),
    /// The engine did not register it.
    Engine(EngineError),
}

/// Reads the plugin's settings into its servers' environment, then
/// registers it with the engine, unless a required one is empty.
async fn start(
    inner: &Inner,
    decls: &[SettingDecl],
    spec: &PluginEngineSpec,
) -> Result<Started, StartError> {
    let Some(mut spec) = settings::launch_spec(&inner.store, decls, spec)
        .await
        .map_err(StartError::Settings)?
    else {
        return Ok(Started::NeedsSettings);
    };
    if let Some(accounts) = inner.accounts.get() {
        for server in &mut spec.servers {
            server.accounts = Some(accounts.clone());
        }
    }
    inner
        .engine
        .register(spec)
        .await
        .map(|()| Started::Registered)
        .map_err(StartError::Engine)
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
/// aloud during a conversation when the answers are, else only shown. The
/// notice asks whether to restart it, unless the user just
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
    publish_state(inner, plugin_id, entry, PluginState::Failed { reason });
    // Still under the lock: an `enable` that follows finds the question.
    let language = inner.bus.language();
    let asked = (plugin_id, entry.plugin.manifest.plugin.name.get(language));
    inner
        .offer
        .announce(&inner.bus, language, delivery, asked, again);
}
