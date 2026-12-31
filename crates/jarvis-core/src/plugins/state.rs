//! What the plugin host and its tasks share: a leaf below `plugins.rs` and
//! its children, so `relaunch.rs` reaches it without importing its parent.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{Engine, PluginId, PluginState, PluginStore, PluginTokens, Requirements};
use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::builtin::BuiltinPlugin;
use super::down_notice::DownNotices;
use super::notices::VoiceOutput;
use super::registry::ToolRegistry;
use super::restarts::Restarts;
use crate::events::EventBus;
use crate::home::HomeBoard;
use crate::plugins_tool::SpokenTool;

/// One plugin's place in the host.
pub(super) struct Entry {
    pub(super) plugin: Arc<BuiltinPlugin>,
    pub(super) state: PluginState,
    pub(super) restarts: Restarts,
    /// Its running task, which starts and watches it, while it is enabled.
    pub(super) run: Option<(CancellationToken, JoinHandle<()>)>,
}

impl Entry {
    /// A plugin the host knows, not started yet.
    #[must_use]
    pub(super) fn new(plugin: Arc<BuiltinPlugin>) -> Self {
        Self {
            plugin,
            state: PluginState::Disabled,
            restarts: Restarts::default(),
            run: None,
        }
    }
}

/// What the host and its tasks share.
pub(super) struct Inner {
    pub(super) engine: Arc<dyn Engine>,
    pub(super) registry: Arc<ToolRegistry>,
    pub(super) bus: EventBus,
    /// The lines under the clock, which a plugin's line enters only while
    /// it runs.
    pub(super) home: HomeBoard,
    pub(super) store: Arc<dyn PluginStore>,
    pub(super) voice_output: VoiceOutput,
    /// The notices of the plugins given up.
    pub(super) down_notices: DownNotices,
    pub(super) plugins: Mutex<BTreeMap<PluginId, Entry>>,
    /// Every plugin's tools, from their manifests, which do not change
    /// while Jarvis runs.
    pub(super) spoken_tools: Arc<[SpokenTool]>,
    /// What each plugin needs of the others, from their manifests.
    pub(super) requirements: Requirements,
    /// The notice relay's task, from [`PluginHost::start`](super::PluginHost::start) to
    /// [`PluginHost::shutdown`](super::PluginHost::shutdown).
    pub(super) relay: Mutex<Option<JoinHandle<()>>>,
    /// Held by `plugin.enable` and `plugin.disable` from check to end, so
    /// two of them on one plugin never overlap.
    pub(super) changes: tokio::sync::Mutex<()>,
    /// Notified whenever a plugin's state changes, so `plugins.enable` can
    /// wait for a newly enabled plugin's tools to be registered without
    /// polling (JAR-415).
    pub(super) state_changed: Notify,
    /// Where the plugins' servers get their linked accounts' short tokens.
    pub(super) accounts: std::sync::OnceLock<PluginTokens>,
}
