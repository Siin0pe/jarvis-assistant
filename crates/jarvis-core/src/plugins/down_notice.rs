//! The notice that says a plugin was given up: shown, never said, and closed
//! once the plugin is turned on or off.

use jarvis_protocol::{Lang, NoticeId, NoticeLevel, PluginId};
use parking_lot::Mutex;

use super::texts;
use crate::events::{Delivery, EventBus};

/// The notice of the last plugin given up, while it can still be closed.
#[derive(Default)]
pub(super) struct DownNotice(Mutex<Option<(PluginId, NoticeId)>>);

impl DownNotice {
    /// Shows that the plugin `name` was given up.
    pub(super) fn show(
        &self,
        bus: &EventBus,
        language: Lang,
        (plugin_id, name): (&PluginId, &str),
    ) {
        let text = texts::given_up(language, name);
        let notice = bus.notify_turn(None, NoticeLevel::Error, text, Delivery::Shown);
        *self.0.lock() = Some((plugin_id.clone(), notice));
    }

    /// Closes the notice about `plugin_id`, turned on or off since.
    pub(super) fn withdraw(&self, bus: &EventBus, plugin_id: &PluginId) {
        let mut shown = self.0.lock();
        if let Some((_, notice)) = shown.take_if(|(down, _)| down == plugin_id) {
            bus.dismiss(notice);
        }
    }
}
