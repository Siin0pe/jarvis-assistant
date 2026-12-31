//! [`PluginHost`]: the built-in plugins' lifecycle (spec §6.4, EF-10,
//! EF-11): enabled and disabled without restart, a crashed plugin restarted
//! three times then given up with a notice, their state published as
//! `plugin.state` and listed by `plugin.list`. Turning a plugin on turns on
//! the plugins it needs; turning one off turns off the plugins that need it
//! (`[plugin] requires`, ADR-0095).
//!
//! The application reads the manifests and skills and gives them
//! ([`BuiltinPlugin`]): the core reads no file (ADR-0023). A plugin's engine
//! side goes through the [`Engine`] (its tools to the [`ToolRegistry`], its
//! policies to the permission gate, its skills to the loop).

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use futures::future;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Engine, NoticeLevel, PluginId, PluginInfo,
    PluginPermission, PluginState, PluginStore, PluginTokens, Requirements, SettingDecl,
    SettingValue,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;

use crate::events::{Delivery, EventBus};
use crate::home::HomeBoard;
use crate::plugins_tool::SpokenTool;

mod builtin;
mod notices;
mod offer;
mod registry;
mod relaunch;
pub(crate) mod restarts;
mod settings;
mod state;
mod supervision;
mod texts;

pub use builtin::BuiltinPlugin;
pub use registry::{PLUGIN_NOTICES_KEPT, ToolRegistry};
pub use restarts::PLUGIN_START_LIMIT;

use notices::NoticeRelay;
pub use notices::VoiceOutput;
use offer::Offer;
use restarts::Restarts;
use state::{Entry, Inner};
use supervision::{launch, set_state, stop, take_run};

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
        voice_output: VoiceOutput,
        plugins: Vec<BuiltinPlugin>,
    ) -> Self {
        let spoken_tools = plugins
            .iter()
            .flat_map(|plugin| &plugin.manifest.engine)
            .flat_map(|engine| &engine.tools)
            .map(|tool| SpokenTool {
                name: tool.name.clone(),
                label: tool.label.clone(),
            })
            .collect();
        let requirements = Requirements::new(plugins.iter().map(|plugin| &plugin.manifest));
        let plugins = plugins
            .into_iter()
            .map(|plugin| {
                let entry = Entry::new(Arc::new(plugin));
                (entry.plugin.manifest.plugin.id.clone(), entry)
            })
            .collect();
        Self {
            inner: Arc::new(Inner {
                engine,
                registry,
                home: HomeBoard::new(bus.clone()),
                bus,
                store,
                voice_output,
                offer: Offer::default(),
                plugins: Mutex::new(plugins),
                spoken_tools,
                requirements,
                relay: Mutex::new(None),
                changes: tokio::sync::Mutex::new(()),
                state_changed: tokio::sync::Notify::new(),
                accounts: std::sync::OnceLock::new(),
            }),
        }
    }

    /// Gives the host the port that lends the plugins' servers their linked
    /// accounts' short tokens at each call.
    #[must_use]
    pub fn with_accounts(self, accounts: PluginTokens) -> Self {
        if self.inner.accounts.set(accounts).is_err() {
            tracing::warn!("the plugin host already lends accounts");
        }
        self
    }

    /// Relays the plugins' notices, then starts the enabled plugins with the
    /// plugins they need, each on its own: one that fails never holds up the
    /// others, and one whose needs cannot be met stays off. Returns at once.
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
                self.inner.home.clone(),
            );
            *self.inner.relay.lock() = Some(tokio::spawn(relay.run(received)));
        }
        let mut plugins = self.inner.plugins.lock();
        let mut wanted = Vec::new();
        for (id, entry) in plugins.iter() {
            if entry.plugin.enabled {
                wanted.push(id.clone());
            }
        }
        for plugin_id in wanted {
            match self.inner.requirements.to_enable(&plugin_id) {
                Ok(order) => {
                    for id in order {
                        if let Some(entry) = plugins.get_mut(&id)
                            && entry.run.is_none()
                        {
                            launch(&self.inner, &id, entry);
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(plugin_id = %plugin_id, %error, "plugin not started");
                }
            }
        }
    }

    /// Every plugin with its state (`plugin.list`, EF-11).
    #[must_use]
    pub fn list(&self) -> Vec<PluginInfo> {
        Self::listed(&self.inner)
    }

    /// The lines under the clock, shared with the background sources
    /// (ADR-0210).
    #[must_use]
    pub fn home(&self) -> HomeBoard {
        self.inner.home.clone()
    }

    /// The plugins of `inner`, with their state.
    fn listed(inner: &Inner) -> Vec<PluginInfo> {
        inner
            .plugins
            .lock()
            .values()
            .map(|entry| PluginInfo {
                manifest: entry.plugin.manifest.clone(),
                state: entry.state.clone(),
                icon_svg: entry.plugin.icon_svg.clone(),
            })
            .collect()
    }

    /// Turns `plugin_id` on and starts it (`plugin.enable`, EF-10), with
    /// the plugins it needs, directly or not, that are off. Returns once
    /// they are starting; `plugin.state` says the rest. A plugin given up
    /// after its crashes starts again with its restarts counted anew.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] when no plugin has this id;
    /// [`CommandError::PluginRequirementMissing`] when a plugin it needs is
    /// not installed and [`CommandError::PluginRequirementCycle`] when it
    /// needs itself through others: then nothing is turned on.
    pub async fn enable(&self, plugin_id: &PluginId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        let launched = {
            let mut plugins = self.inner.plugins.lock();
            if !plugins.contains_key(plugin_id) {
                return Err(unknown(plugin_id));
            }
            let order = self.inner.requirements.to_enable(plugin_id)?;
            let mut launched = Vec::with_capacity(order.len());
            for id in order {
                let Some(entry) = plugins.get_mut(&id) else {
                    continue;
                };
                if entry.run.is_some() {
                    continue;
                }
                entry.restarts = Restarts::default();
                entry.relaunched = matches!(entry.state, PluginState::Failed { .. })
                    .then(tokio::time::Instant::now);
                self.inner.offer.withdraw(&self.inner.bus, &id);
                launch(&self.inner, &id, entry);
                launched.push(id);
            }
            launched
        };
        for id in &launched {
            self.record(id, true).await;
        }
        Ok(())
    }

    /// Stops `plugin_id` and turns it off (`plugin.disable`, EF-10), with
    /// the plugins that need it, directly or not, that are on, each one
    /// ahead of those it needs: their tools, skills and servers are gone when
    /// this returns. When any dependent plugin was running and turned off
    /// too, publishes a shown info notice naming them (ADR-0160).
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] when no plugin has this id.
    pub async fn disable(&self, plugin_id: &PluginId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        let mut also_off = Vec::new();
        let runs: Vec<(PluginId, Option<JoinHandle<()>>)> = {
            let mut plugins = self.inner.plugins.lock();
            if !plugins.contains_key(plugin_id) {
                return Err(unknown(plugin_id));
            }
            self.inner
                .requirements
                .to_disable(plugin_id)
                .into_iter()
                .filter_map(|id| {
                    let entry = plugins.get_mut(&id)?;
                    // The plugin asked for is turned off whatever its
                    // state; one that needs it, only when it runs.
                    if &id != plugin_id {
                        entry.run.as_ref()?;
                        // Kept out of the lock to publish after the stop loop.
                        let name = entry
                            .plugin
                            .manifest
                            .plugin
                            .name
                            .get(self.inner.bus.language());
                        also_off.push(name.to_owned());
                    }
                    self.inner.offer.withdraw(&self.inner.bus, &id);
                    let run = take_run(entry);
                    Some((id, run))
                })
                .collect()
        };
        for (id, run) in runs {
            stop(&self.inner, &id, run).await;
            set_state(&self.inner, &id, PluginState::Disabled);
            self.record(&id, false).await;
        }
        if !also_off.is_empty() {
            self.inner.bus.notify(
                NoticeLevel::Info,
                texts::also_disabled(self.inner.bus.language(), &also_off),
                Delivery::Shown,
            );
        }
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

    /// The values of `plugin_id`'s settings for its settings screen
    /// (`plugin.settings`): each one recorded or defaulted, the secrets
    /// only named, never their values.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] when no plugin has this id, and
    /// [`CommandError::Unavailable`] when the store cannot be read.
    pub async fn settings(&self, plugin_id: &PluginId) -> Result<CommandOutcome, CommandError> {
        let decls = self.decls(plugin_id)?;
        let recorded = settings::screen(&self.inner.store, plugin_id, &decls).await?;
        Ok(CommandOutcome::PluginSettings {
            values: recorded.values,
            secrets_set: recorded.secrets_set,
        })
    }

    /// Changes `plugin_id`'s settings (`plugin.configure`): checked against
    /// its manifest, recorded, then the plugin restarts if it runs, so its
    /// servers read the new values. A plugin turned off keeps them for its
    /// next start.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownPlugin`] when no plugin has this id,
    /// [`CommandError::InvalidArgument`] when a value does not fit its
    /// setting (nothing is recorded), and [`CommandError::Unavailable`]
    /// when the store refuses them.
    pub async fn configure(
        &self,
        plugin_id: &PluginId,
        values: BTreeMap<String, Option<SettingValue>>,
    ) -> Result<(), CommandError> {
        let decls = self.decls(plugin_id)?;
        settings::check(&decls, &values)?;
        let _changing = self.inner.changes.lock().await;
        settings::save(&self.inner.store, plugin_id, &decls, values).await?;
        let run = {
            let mut plugins = self.inner.plugins.lock();
            let Some(entry) = plugins.get_mut(plugin_id) else {
                return Err(unknown(plugin_id));
            };
            if entry.run.is_none() {
                return Ok(());
            }
            take_run(entry)
        };
        stop(&self.inner, plugin_id, run).await;
        let mut plugins = self.inner.plugins.lock();
        if let Some(entry) = plugins.get_mut(plugin_id)
            && entry.run.is_none()
        {
            entry.restarts = Restarts::default();
            launch(&self.inner, plugin_id, entry);
        }
        Ok(())
    }

    /// The settings `plugin_id`'s manifest declares.
    fn decls(&self, plugin_id: &PluginId) -> Result<Vec<SettingDecl>, CommandError> {
        self.inner
            .plugins
            .lock()
            .get(plugin_id)
            .map(|entry| entry.plugin.manifest.settings.clone())
            .ok_or_else(|| unknown(plugin_id))
    }

    /// Handles `plugin.list`, `plugin.enable`, `plugin.disable`,
    /// `plugin.settings` and `plugin.configure`; gives any other command
    /// back.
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
            Command::PluginSettings { plugin_id } => match self.settings(&plugin_id).await {
                Ok(outcome) => outcome,
                Err(error) => CommandOutcome::Rejected { error },
            },
            Command::PluginConfigure { plugin_id, values } => {
                done(self.configure(&plugin_id, values).await)
            }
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
            texts::not_recorded(self.inner.bus.language(), &name(&self.inner, plugin_id)),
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
        |entry| {
            let name = entry.plugin.manifest.plugin.name.get(inner.bus.language());
            name.to_owned()
        },
    )
}
