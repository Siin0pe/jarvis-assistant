//! What comes next (JAR-543): each plugin that runs pushes its nearest item,
//! and the nearest of them is published (`upcoming.changed`) when it changes.
//! The core names no source: a title is only shown, never logged.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{Event, PluginId, UpcomingItem};
use parking_lot::Mutex;

use crate::events::EventBus;

/// A title's most characters; a longer one is cut, never refused.
const TITLE_CHARS: usize = 300;

/// The latest time a date holds, in milliseconds (ECMA-262, « Time Values
/// and Time Range »): past it, the HUD cannot write the time.
const LATEST_MS: u64 = 8_640_000_000_000_000;

/// The nearest item of the plugins that run. Cloned to each part that
/// changes it; all share one state.
#[derive(Debug, Clone)]
pub(crate) struct Upcoming {
    bus: EventBus,
    /// Held while a change is published, so the events keep its order.
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    /// The plugins that run, each with what it last pushed: at most one item
    /// per installed plugin.
    sources: BTreeMap<PluginId, Option<UpcomingItem>>,
    /// What was published last.
    published: Option<UpcomingItem>,
}

impl Upcoming {
    /// No source, nothing published.
    pub(crate) fn new(bus: EventBus) -> Self {
        Self {
            bus,
            state: Arc::default(),
        }
    }

    /// `plugin_id` starts, or starts again: what an earlier run pushed goes.
    pub(crate) fn open(&self, plugin_id: &PluginId) {
        let mut state = self.state.lock();
        state.sources.insert(plugin_id.clone(), None);
        self.publish(&mut state);
    }

    /// `plugin_id` stopped: its item goes, and nothing it still has queued
    /// is taken.
    pub(crate) fn close(&self, plugin_id: &PluginId) {
        let mut state = self.state.lock();
        state.sources.remove(plugin_id);
        self.publish(&mut state);
    }

    /// Takes what `plugin_id` has next; dropped when it does not run.
    pub(crate) fn set(&self, plugin_id: &PluginId, next: Option<UpcomingItem>) {
        let mut state = self.state.lock();
        let Some(source) = state.sources.get_mut(plugin_id) else {
            tracing::debug!(plugin_id = %plugin_id, "upcoming item of a stopped plugin dropped");
            return;
        };
        let next = next.filter(|item| {
            let held = item.at_ms.get() <= LATEST_MS;
            if !held {
                tracing::warn!(plugin_id = %plugin_id, "upcoming item past every date dropped");
            }
            held
        });
        *source = next.map(cut);
        self.publish(&mut state);
    }

    /// Publishes the nearest item when it is not the one published last.
    fn publish(&self, state: &mut State) {
        let next = state
            .sources
            .values()
            .flatten()
            .min_by_key(|item| item.at_ms);
        if next == state.published.as_ref() {
            return;
        }
        // The state keeps its copy, to publish only what changes.
        state.published = next.cloned();
        let next = state.published.clone();
        self.bus.publish(None, Event::UpcomingChanged { next });
    }
}

/// `item` with its title cut at [`TITLE_CHARS`].
fn cut(mut item: UpcomingItem) -> UpcomingItem {
    if let Some((end, _)) = item.title.char_indices().nth(TITLE_CHARS) {
        item.title.truncate(end);
    }
    item
}

#[cfg(test)]
mod tests;
