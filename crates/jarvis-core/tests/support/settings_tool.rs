//! The doubles of the settings tools' test files: Jarvis as the shell
//! assembles it.

use std::sync::Arc;

use jarvis_core::{
    AgentLoop, EventBus, Memory, MemoryLink, Orchestrator, OrchestratorPorts, OwnFolders,
    PermissionGate, Profiles, SessionManager, SettingsLink,
};
use jarvis_protocol::mock::{MockMemoryStore, MockSessionStore, MockSettingsStore, MockVoiceLink};
use jarvis_protocol::{Engine, EventEnvelope, PermissionSettings, PluginEngineSpec, PluginId};
use jarvis_protocol::{ToolAsk, ToolEffect, ToolPolicy};
use tokio::sync::broadcast;

use crate::support::fakes::{self, Answer, FakeTools, MockChatModel, calls, returns};
use crate::support::orchestrator::{self as support, FakeProfiles, FixedClock};
use crate::support::permissions::{DATA, MODELS, Paths, Saved};

pub(crate) struct Setup<P = FakeProfiles> {
    pub(crate) orchestrator: Arc<Orchestrator>,
    pub(crate) gate: PermissionGate,
    pub(crate) events: broadcast::Receiver<EventEnvelope>,
    pub(crate) model: Arc<MockChatModel>,
    pub(crate) profiles: Arc<P>,
    pub(crate) store: Arc<MockSettingsStore>,
    pub(crate) saved: Arc<Saved>,
    pub(crate) bus: EventBus,
    pub(crate) voice: Arc<MockVoiceLink>,
    /// What the memory kept (`memory.remember`).
    pub(crate) memory: Arc<MockMemoryStore>,
}

/// Jarvis as the shell assembles it: the loop's settings tools answered by
/// the orchestrator, its cards the gate's. A plugin tool, `web.fetch`,
/// returns `fetched`.
pub(crate) async fn setup(
    answers: Vec<Answer>,
    permissions: PermissionSettings,
    fetched: &str,
) -> Setup {
    setup_with_profiles(answers, permissions, fetched, Arc::new(FakeProfiles::new())).await
}

/// [`setup`] with its model profiles given by the test, for the ones that
/// switch the way `ProfileManager` does.
pub(crate) async fn setup_with_profiles<P: Profiles + 'static>(
    answers: Vec<Answer>,
    permissions: PermissionSettings,
    fetched: &str,
    profiles: Arc<P>,
) -> Setup<P> {
    setup_with_engine(answers, permissions, fetched, profiles, |engine| engine).await
}

/// [`setup_with_profiles`] with the agent loop wrapped by `wrap`, for a test
/// that holds a turn's engine.
pub(crate) async fn setup_with_engine<P: Profiles + 'static>(
    answers: Vec<Answer>,
    permissions: PermissionSettings,
    fetched: &str,
    profiles: Arc<P>,
    wrap: impl FnOnce(Arc<dyn Engine>) -> Arc<dyn Engine>,
) -> Setup<P> {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let saved = Arc::new(Saved::default());
    let gate = PermissionGate::new(
        bus.clone(),
        Arc::new(Paths),
        saved.clone(),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[],
        },
        permissions,
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.web", "web.fetch", returns(fetched))]);
    let link = SettingsLink::default();
    let memory_link = MemoryLink::default();
    let memory_store = Arc::new(MockMemoryStore::new());
    let memory = Arc::new(Memory::new(memory_store.clone()));
    let engine = AgentLoop::new(model.clone(), tools, Arc::new(gate.clone()))
        .with_memory(Arc::clone(&memory))
        .with_settings_tools(link.clone())
        .with_memory_tool(memory_link.clone());
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.web"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: vec![ToolPolicy {
                name: "web.fetch".to_owned(),
                effect: ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: true,
                    ask: ToolAsk::Never,
                },
                confirm_when: None,
                shallow: false,
                summary: None,
                paths: Vec::new(),
                path_lookup: None,
                ids: Vec::new(),
                always_allow_by: None,
                content_by: None,
                untrusted_output: true,
                hears_request: false,
                mail: None,
                opens: Vec::new(),
                slow: None,
                receipt: None,
                suggestion: None,
                label: None,
                card: Vec::new(),
            }],
        })
        .await
        .unwrap();
    let store = Arc::new(MockSettingsStore::new(true));
    let voice = Arc::new(MockVoiceLink::default());
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: wrap(Arc::new(engine)),
            judge: Arc::new(jarvis_protocol::mock::MockSpeechJudge::new(Vec::new())),
            voice: voice.clone(),
            profiles: profiles.clone(),
            cards: Arc::new(gate.clone()),
            settings: store.clone(),
            sessions: Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
            memory: Arc::clone(&memory),
            clock: Arc::new(FixedClock),
        },
        bus.clone(),
        support::config(true),
    ));
    orchestrator.answer_settings_tools(&link);
    orchestrator.answer_memory_tool(&memory_link);
    Setup {
        orchestrator,
        gate,
        events,
        model,
        profiles,
        store,
        saved,
        bus,
        voice,
        memory: memory_store,
    }
}

pub(crate) fn set(key: &str, value: &str) -> Answer {
    calls(&[(
        "settings.set",
        &format!(r#"{{"key":"{key}","value":{value}}}"#),
    )])
}
