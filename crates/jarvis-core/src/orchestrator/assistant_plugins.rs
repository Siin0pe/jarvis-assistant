//! The orchestrator's side of the plugin host: it binds the links that reach
//! it.

use super::Orchestrator;
use crate::plugins::PluginHost;
use crate::plugins_tool::PluginLink;

impl Orchestrator {
    /// Lets `host` answer the `plugins.enable` of the loop that holds `link`.
    pub fn answer_plugins(&self, host: &PluginHost, link: &PluginLink) {
        host.answer(&[&self.plugins, link]);
    }
}
