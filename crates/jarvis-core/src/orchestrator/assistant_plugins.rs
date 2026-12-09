//! The orchestrator's side of turning a plugin on again by voice (JAR-176):
//! it gives the host what the user says, and tells it when a conversation is
//! on.

use std::sync::Arc;

use jarvis_protocol::ListenState;
use tracing::Instrument;

use super::Orchestrator;
use crate::plugins::PluginHost;
use crate::plugins_tool::PluginLink;

impl Orchestrator {
    /// « oui, relance-le »: starts turning on the plugin that waits for it;
    /// whether one did. Apart: it waits for the host and the disk, and what
    /// the user says next must still be heard.
    pub(super) fn relaunch_apart(&self) -> bool {
        if !self.plugins.offers_relaunch() {
            return false;
        }
        self.records
            .spawn(self.plugins.clone().relaunch().in_current_span());
        true
    }

    /// Lets `host` answer « oui, relance-le » and the `plugins.enable` of the
    /// loop that holds `link`. A plugin given up is then said aloud only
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
