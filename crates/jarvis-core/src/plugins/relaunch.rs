//! Turning a plugin on again by voice: what the host answers to
//! `plugins.enable` and to « oui, relance-le »; and the plugins it lists to
//! `plugins.list`.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{PluginId, PluginInfo, PluginState};

use super::PluginHost;
use super::restarts::PLUGIN_START_LIMIT;
use super::state::{Entry, Inner};
use crate::plugins_tool::{PluginControl, PluginLink, SpokenTool, is_named};

impl PluginHost {
    /// Answers the `plugins.enable` and the « relance-le » of those who hold
    /// `link`; a plugin given up is said aloud only while `in_conversation`.
    pub(crate) fn answer(
        &self,
        links: &[&PluginLink],
        in_conversation: Arc<dyn Fn() -> bool + Send + Sync>,
    ) {
        self.inner.offer.follow(in_conversation);
        let control: Arc<dyn PluginControl> = Arc::clone(&self.inner) as _;
        for link in links {
            link.bind(Arc::downgrade(&control));
        }
    }

    /// The plugin whose name or id is `said`, whatever the case.
    fn find(&self, said: &str) -> Result<(PluginId, String), String> {
        let plugins = self.inner.plugins.lock();
        plugins
            .iter()
            .find(|(_, entry)| is_named(&entry.plugin.manifest, said))
            .map(|(id, entry)| (id.clone(), entry.plugin.manifest.plugin.name.clone()))
            .ok_or_else(|| {
                let names: Vec<&str> = plugins
                    .values()
                    .map(|entry| entry.plugin.manifest.plugin.name.as_str())
                    .collect();
                format!("no such plugin; the plugins are: {}", names.join(", "))
            })
    }
}

#[async_trait]
impl PluginControl for Inner {
    fn has_plugins(&self) -> bool {
        !self.plugins.lock().is_empty()
    }

    fn plugins(&self) -> Vec<PluginInfo> {
        PluginHost::listed(self)
    }

    fn spoken_tools(&self) -> Arc<[SpokenTool]> {
        Arc::clone(&self.spoken_tools)
    }

    async fn enable_named(
        self: Arc<Self>,
        named: String,
        confirmed: bool,
    ) -> Result<String, String> {
        let host = PluginHost { inner: self };
        let (id, name) = host.find(&named)?;
        let state = host
            .inner
            .plugins
            .lock()
            .get(&id)
            .map(|entry| entry.state.clone());
        // The user had turned on a plugin given up. One the user left off
        // turns on only on the user's « oui » on its card: the model never
        // widens its own rights.
        match state {
            Some(PluginState::Failed { .. }) => {
                host.enable(&id).await.map_err(|err| err.to_string())?;
                wait_enabled(&host.inner, &id, &name).await
            }
            Some(PluginState::Disabled) if confirmed => {
                host.enable(&id).await.map_err(|err| err.to_string())?;
                wait_enabled(&host.inner, &id, &name).await
            }
            Some(PluginState::Disabled) | None => Err(format!(
                "the {name} plugin is off and the user did not turn it on"
            )),
            Some(PluginState::Starting | PluginState::Restarting { .. }) => {
                wait_enabled(&host.inner, &id, &name).await
            }
            Some(PluginState::Running) => Ok(format!(
                "The {name} plugin is already on and its tools are available. Continue the user's request now."
            )),
        }
    }

    fn offers_relaunch(&self) -> bool {
        self.offer.pending(&self.bus).is_some()
    }

    async fn relaunch(self: Arc<Self>) {
        let Some(id) = self.offer.pending(&self.bus) else {
            return;
        };
        let host = PluginHost { inner: self };
        if let Err(err) = host.enable(&id).await {
            tracing::warn!(plugin_id = %id, error = %err, "plugin not restarted");
        }
    }
}

/// Readiness of a plugin that `plugins.enable` just started.
enum Ready {
    Running,
    Failed(String),
    Stopped,
    Waiting,
}

fn check_ready(plugins: &BTreeMap<PluginId, Entry>, id: &PluginId, required: &[PluginId]) -> Ready {
    let Some(entry) = plugins.get(id) else {
        return Ready::Stopped;
    };
    match &entry.state {
        PluginState::Failed { reason } => return Ready::Failed(reason.clone()),
        PluginState::Disabled => return Ready::Stopped,
        PluginState::Starting | PluginState::Restarting { .. } => return Ready::Waiting,
        PluginState::Running => {}
    }
    for dep in required {
        if let Some(dep_entry) = plugins.get(dep)
            && matches!(
                dep_entry.state,
                PluginState::Starting | PluginState::Restarting { .. }
            )
        {
            return Ready::Waiting;
        }
    }
    Ready::Running
}

/// Waits for `id` (and any plugins it requires) to finish starting within
/// [`PLUGIN_START_LIMIT`], so its tools are registered in the registry
/// before the agent loop refreshes the turn's tools (JAR-415).
async fn wait_enabled(inner: &Inner, id: &PluginId, name: &str) -> Result<String, String> {
    let required = inner
        .requirements
        .to_enable(id)
        .unwrap_or_else(|_| vec![id.clone()]);
    let deadline = tokio::time::Instant::now() + PLUGIN_START_LIMIT;
    loop {
        // Register the waiter before locking `plugins`, so a transition
        // right after the lock drops cannot be missed.
        let notified = inner.state_changed.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        let outcome = {
            let plugins = inner.plugins.lock();
            check_ready(&plugins, id, &required)
        };
        match outcome {
            Ready::Running => {
                return Ok(format!(
                    "The {name} plugin is now on and its tools are available. Continue the user's request now."
                ));
            }
            Ready::Failed(reason) => {
                return Err(format!("the {name} plugin could not start: {reason}"));
            }
            Ready::Stopped => {
                return Err(format!("the {name} plugin was turned off before starting"));
            }
            Ready::Waiting => {}
        }
        if tokio::time::timeout_at(deadline, notified).await.is_err() {
            return Ok(format!(
                "The {name} plugin is still starting: its tools come with the user's next request."
            ));
        }
    }
}
