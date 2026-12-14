//! Turning a plugin on again by voice: what the host answers to
//! `plugins.enable` and to « oui, relance-le »; and the plugins it lists to
//! `plugins.list`.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{PluginId, PluginInfo, PluginState};

use super::PluginHost;
use super::state::Inner;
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
                Ok(format!("The {name} plugin is starting."))
            }
            Some(PluginState::Disabled) if confirmed => {
                host.enable(&id).await.map_err(|err| err.to_string())?;
                Ok(format!(
                    "The {name} plugin is turning on: its tools come with the user's next request."
                ))
            }
            Some(PluginState::Disabled) | None => Err(format!(
                "the {name} plugin is off and the user did not turn it on"
            )),
            Some(_) => Ok(format!("The {name} plugin is already on.")),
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
