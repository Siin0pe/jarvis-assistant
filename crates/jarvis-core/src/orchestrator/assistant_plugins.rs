//! The orchestrator's side of the plugin host: it binds the links that reach
//! it, and tells it when a conversation is on.

use std::sync::Arc;

use jarvis_protocol::ListenState;

use super::Orchestrator;
use crate::plugins::PluginHost;
use crate::plugins_tool::PluginLink;

impl Orchestrator {
    /// Lets `host` answer the `plugins.enable` of the loop that holds `link`. A plugin given up is then said aloud only
    /// during a conversation.
    pub fn answer_plugins(self: &Arc<Self>, host: &PluginHost, link: &PluginLink) {
        let listen = Arc::downgrade(&self.listen);
        host.answer(
            &[&self.plugins, link],
            Arc::new(move || {
                listen
                    .upgrade()
                    .is_some_and(|listen| listen.state() == ListenState::Active)
            }),
        );
    }
}
