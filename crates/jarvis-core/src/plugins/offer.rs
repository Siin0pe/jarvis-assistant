//! The question a plugin given up asks, « Tu veux que je le relance ? »
//! (JAR-176): which plugin it is about, and how the notice reaches the user.

use std::sync::{Arc, OnceLock};

use jarvis_protocol::{Lang, NoticeId, NoticeLevel, PluginId};
use parking_lot::Mutex;

use super::texts;
use crate::events::{Delivery, EventBus};

/// Whether a conversation is on.
pub(super) type InConversation = Arc<dyn Fn() -> bool + Send + Sync>;

/// The plugin waiting for the user's answer.
#[derive(Default)]
pub(super) struct Offer {
    pending: Mutex<Option<(PluginId, NoticeId)>>,
    /// Unset, a plugin given up is said as the answers are.
    in_conversation: OnceLock<InConversation>,
}

impl Offer {
    /// Says from now on whether a conversation is on; once.
    pub(super) fn follow(&self, in_conversation: InConversation) {
        if self.in_conversation.set(in_conversation).is_err() {
            tracing::warn!("the plugin host already follows a conversation");
        }
    }

    /// The plugin the user is asked about, while its notice is open: one
    /// the user dismissed asks nothing any more.
    pub(super) fn pending(&self, bus: &EventBus) -> Option<PluginId> {
        let pending = self.pending.lock();
        let (plugin_id, notice) = pending.as_ref()?;
        bus.is_open(notice).then(|| plugin_id.clone())
    }

    /// Forgets the question about `plugin_id` and closes its notice: the
    /// user answered it.
    pub(super) fn withdraw(&self, bus: &EventBus, plugin_id: &PluginId) {
        let mut pending = self.pending.lock();
        if let Some((_, notice)) = pending.take_if(|(asked, _)| asked == plugin_id) {
            bus.dismiss(notice);
        }
    }

    /// How a plugin given up is told: aloud during a conversation when the
    /// answers are spoken, else only shown.
    pub(super) fn delivery(&self, voice_output: impl FnOnce() -> bool) -> Delivery {
        let heard = self.in_conversation.get().is_none_or(|on| on());
        Delivery::as_answers(heard && voice_output())
    }

    /// Tells the user the plugin `name` was given up, and asks whether to
    /// restart it unless it failed `again` right after the user turned it
    /// on, so nothing loops.
    pub(super) fn announce(
        &self,
        bus: &EventBus,
        language: Lang,
        delivery: Delivery,
        (plugin_id, name): (&PluginId, &str),
        again: bool,
    ) {
        let text = if again {
            texts::given_up_again(language, name)
        } else {
            texts::given_up(language, name)
        };
        let notice = bus.notify_turn(None, NoticeLevel::Error, text, delivery);
        if !again {
            *self.pending.lock() = Some((plugin_id.clone(), notice));
        }
    }
}
