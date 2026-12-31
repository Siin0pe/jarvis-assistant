//! The notices that say a plugin was given up: shown, never said, and each
//! closed once its plugin is turned on or off.

use std::collections::BTreeMap;

use jarvis_protocol::{Lang, NoticeId, NoticeLevel, PluginId};
use parking_lot::Mutex;

use super::texts;
use crate::events::{Delivery, EventBus};

/// The notice of each plugin given up, until its plugin is turned on or off.
#[derive(Default)]
pub(super) struct DownNotices(Mutex<BTreeMap<PluginId, NoticeId>>);

impl DownNotices {
    /// Shows that the plugin `name` was given up.
    pub(super) fn show(
        &self,
        bus: &EventBus,
        language: Lang,
        (plugin_id, name): (&PluginId, &str),
    ) {
        let text = texts::given_up(language, name);
        let notice = bus.notify_turn(None, NoticeLevel::Error, text, Delivery::Shown);
        self.0.lock().insert(plugin_id.clone(), notice);
    }

    /// Closes the notice about `plugin_id`, turned on or off since.
    pub(super) fn withdraw(&self, bus: &EventBus, plugin_id: &PluginId) {
        if let Some(notice) = self.0.lock().remove(plugin_id) {
            bus.dismiss(notice);
        }
    }
}
