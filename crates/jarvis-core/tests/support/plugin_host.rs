//! A plugin host on the fake MCP launcher, and waits on its events. Shared
//! by the plugin tests, with `fakes.rs` and `mcp.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jarvis_core::{AgentLoop, BuiltinPlugin, EventBus, PluginHost, ToolExecutor, ToolRegistry};
use jarvis_protocol::{
    Engine, Event, EventEnvelope, HomeSurface, Lang, Localized, McpServerSpec, Notice, PLUGIN_API,
    PluginEngineSpec, PluginId, PluginManifest, PluginMeta, PluginPermission, PluginState, Theme,
};
use tokio::sync::broadcast;

use crate::support::fakes::{FakeGate, model};
use crate::support::mcp::{FakeLauncher, FakePluginStore};

pub(crate) const WAIT: Duration = Duration::from_secs(5);

pub(crate) fn plugin(
    id: &str,
    command: &str,
    enabled: bool,
    permissions: Vec<PluginPermission>,
) -> BuiltinPlugin {
    let plugin_id = PluginId::new(id);
    let home = permissions
        .contains(&PluginPermission::Notify)
        .then_some(HomeSurface {
            line: true,
            read: None,
            credit: None,
        });
    BuiltinPlugin {
        manifest: PluginManifest {
            plugin: PluginMeta {
                id: plugin_id.clone(),
                name: Localized::new(id.trim_start_matches("jarvis.")),
                description: Localized::new(""),
                version: "0.1.0".to_owned(),
                api: PLUGIN_API.to_owned(),
                default_enabled: enabled,
                permissions,
                hosts: Vec::new(),
                requires: Vec::new(),
                icon: None,
            },
            engine: None,
            front: None,
            home,
            settings: Vec::new(),
            accounts: Vec::new(),
        },
        engine: Some(PluginEngineSpec {
            plugin_id,
            servers: vec![McpServerSpec {
                name: "main".to_owned(),
                prepare_cards: false,
                home_read: None,
                command: command.to_owned(),
                args: Vec::new(),
                env: Vec::new(),
                accounts: None,
            }],
            skills: Vec::new(),
            tools: Vec::new(),
        }),
        enabled,
        icon_svg: None,
        team: true,
    }
}

/// `plugin`, needing the plugins `requires` names.
pub(crate) fn requiring(mut plugin: BuiltinPlugin, requires: &[&str]) -> BuiltinPlugin {
    plugin.manifest.plugin.requires = requires.iter().map(|id| PluginId::new(*id)).collect();
    plugin
}

pub(crate) struct Setup {
    pub(crate) host: PluginHost,
    /// The bus the host publishes on.
    pub(crate) bus: EventBus,
    pub(crate) launcher: Arc<FakeLauncher>,
    pub(crate) registry: Arc<ToolRegistry>,
    pub(crate) store: Arc<FakePluginStore>,
    /// The answers' `voice.output` the host reads.
    pub(crate) voice: Arc<AtomicBool>,
    pub(crate) events: broadcast::Receiver<EventEnvelope>,
}

pub(crate) fn setup(
    launcher: Arc<FakeLauncher>,
    plugins: Vec<BuiltinPlugin>,
    store: FakePluginStore,
) -> Setup {
    setup_in(Lang::Fr, launcher, plugins, store)
}

pub(crate) fn setup_in(
    language: Lang,
    launcher: Arc<FakeLauncher>,
    plugins: Vec<BuiltinPlugin>,
    store: FakePluginStore,
) -> Setup {
    let registry = Arc::new(ToolRegistry::new(launcher.clone()));
    let engine: Arc<dyn Engine> = Arc::new(AgentLoop::new(
        model(Vec::new()),
        registry.clone(),
        FakeGate::allowing(),
    ));
    let bus = EventBus::with_theme_and_language(Theme::default(), language);
    let events = bus.subscribe();
    let store = Arc::new(store);
    let voice = Arc::new(AtomicBool::new(true));
    let voice_output = {
        let voice = Arc::clone(&voice);
        Arc::new(move || voice.load(Ordering::SeqCst))
    };
    let host = PluginHost::new(
        engine,
        registry.clone(),
        bus.clone(),
        store.clone(),
        voice_output,
        plugins,
    );
    Setup {
        host,
        bus,
        launcher,
        registry,
        store,
        voice,
        events,
    }
}

/// Waits for the next event `pick` keeps.
pub(crate) async fn next<T>(
    events: &mut broadcast::Receiver<EventEnvelope>,
    mut pick: impl FnMut(Event) -> Option<T>,
) -> T {
    tokio::time::timeout(WAIT, async {
        loop {
            let envelope = events.recv().await.expect("bus closed");
            if let Some(found) = pick(envelope.event) {
                return found;
            }
        }
    })
    .await
    .expect("no such event in time")
}

pub(crate) async fn state_of(
    events: &mut broadcast::Receiver<EventEnvelope>,
    id: &str,
) -> PluginState {
    next(events, |event| match event {
        Event::PluginState { plugin_id, state } if plugin_id.as_str() == id => Some(state),
        _ => None,
    })
    .await
}

pub(crate) async fn tool_names(registry: &ToolRegistry) -> Vec<String> {
    registry
        .tools()
        .await
        .into_iter()
        .map(|tool| tool.spec.name)
        .collect()
}

/// Waits for the next notice.
pub(crate) async fn notice_of(events: &mut broadcast::Receiver<EventEnvelope>) -> Notice {
    next(events, |event| match event {
        Event::Notice { notice } => Some(notice),
        _ => None,
    })
    .await
}
