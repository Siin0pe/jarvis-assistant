//! The lines of the running sources, kept under one lock while a change is
//! published so the events keep their order.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{
    Event, HOME_LINE_TEXT_CHARS, HomeEntry, HomeLine, HomeOpen, Localized, PluginId, PluginManifest,
};
use parking_lot::Mutex;

use crate::events::EventBus;

/// The latest time a date holds, in milliseconds (ECMA-262, « Time Values
/// and Time Range »): past it, the HUD cannot write the time.
pub(crate) const LATEST_MS: u64 = 8_640_000_000_000_000;

/// What a source declared in its manifest or by its connector: it has a
/// line, and what a click on it may open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HomeDecl {
    /// The source declared a line.
    pub line: bool,
    /// Its line may open its window.
    pub window: bool,
    /// Its line may open its credit link.
    pub credit: bool,
}

impl HomeDecl {
    /// The declaration of a plugin's manifest.
    #[must_use]
    pub fn plugin(manifest: &PluginManifest) -> Self {
        Self {
            line: manifest
                .home
                .as_ref()
                .is_some_and(|home| home.line || home.read.is_some()),
            window: manifest
                .front
                .as_ref()
                .is_some_and(|front| front.window.is_some()),
            credit: manifest
                .home
                .as_ref()
                .is_some_and(|home| home.credit.is_some()),
        }
    }

    /// The declaration of a connected source whose connector offers a line.
    #[must_use]
    pub const fn connection() -> Self {
        Self {
            line: true,
            window: false,
            credit: false,
        }
    }
}

/// The lines of the running sources. Cloned to each part that changes them;
/// all share one state.
#[derive(Debug, Clone)]
pub struct HomeBoard {
    bus: EventBus,
    /// Held while a change is published, so the events keep its order.
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    /// The running sources, each with what it declared and its line.
    sources: BTreeMap<PluginId, Source>,
    /// What was published last.
    published: Vec<HomeEntry>,
}

#[derive(Debug)]
struct Source {
    decl: HomeDecl,
    line: Option<HomeLine>,
}

impl HomeBoard {
    /// No source, nothing published.
    #[must_use]
    pub fn new(bus: EventBus) -> Self {
        Self {
            bus,
            state: Arc::default(),
        }
    }

    /// `source` starts, or starts again: what an earlier run sent goes.
    pub(crate) fn open(&self, source: &PluginId, decl: HomeDecl) {
        let mut state = self.state.lock();
        // A copy: the map's key outlives the call.
        state
            .sources
            .insert(source.clone(), Source { decl, line: None });
        self.publish(&mut state);
    }

    /// `source` stopped: its line goes, and nothing it still has queued is
    /// taken.
    pub(crate) fn close(&self, source: &PluginId) {
        let mut state = self.state.lock();
        state.sources.remove(source);
        self.publish(&mut state);
    }

    /// Takes the line `source` sends; dropped when the source does not run,
    /// declared no line, or opened something its declaration does not allow.
    pub(crate) fn set(&self, source: &PluginId, line: Option<HomeLine>) {
        let mut state = self.state.lock();
        let Some(held) = state.sources.get_mut(source) else {
            tracing::debug!(plugin_id = %source, "home line of a stopped source dropped");
            return;
        };
        if !held.decl.line {
            tracing::debug!(plugin_id = %source, "home line of a source that declared none dropped");
            return;
        }
        held.line = line.and_then(|line| normalized(line, held.decl));
        self.publish(&mut state);
    }

    /// Publishes the lines of the sources that hold one when they change.
    fn publish(&self, state: &mut State) {
        let lines: Vec<HomeEntry> = state
            .sources
            .iter()
            .filter_map(|(source, held)| {
                let line = held.line.as_ref()?;
                Some(HomeEntry {
                    source: source.clone(),
                    lead: line.lead.clone(),
                    text: line.text.clone(),
                    until_ms: line.until_ms,
                    open: line.open,
                })
            })
            .collect();
        if lines == state.published {
            return;
        }
        // The state keeps its copy, to publish only what changes.
        state.published.clone_from(&lines);
        self.bus.publish(None, Event::HomeChanged { lines });
    }
}

/// `line` when its open target is declared, its end is a date the HUD can
/// write and its texts are cut at [`HOME_LINE_TEXT_CHARS`].
fn normalized(mut line: HomeLine, decl: HomeDecl) -> Option<HomeLine> {
    match line.open {
        Some(HomeOpen::Window) if !decl.window => {
            tracing::warn!("home line opens a window its manifest does not declare, dropped");
            return None;
        }
        Some(HomeOpen::Credit) if !decl.credit => {
            tracing::warn!("home line opens a credit its manifest does not declare, dropped");
            return None;
        }
        _ => {}
    }
    if line.until_ms.is_some_and(|until| until.get() > LATEST_MS) {
        tracing::warn!("home line ends past every date, dropped");
        return None;
    }
    line.text = cut(&line.text);
    line.lead = line.lead.as_ref().map(cut);
    Some(line)
}

/// `text` with each of its languages cut at [`HOME_LINE_TEXT_CHARS`].
fn cut(text: &Localized) -> Localized {
    let mut cut = None;
    for (lang, value) in text.entries() {
        let value = match value.char_indices().nth(HOME_LINE_TEXT_CHARS) {
            Some((end, _)) => &value[..end],
            None => value,
        };
        cut = Some(match cut {
            Some(text) => Localized::with(text, lang, value),
            None => Localized::new(value),
        });
    }
    cut.unwrap_or_else(|| Localized::new(""))
}
