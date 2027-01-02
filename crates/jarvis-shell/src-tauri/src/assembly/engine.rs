//! The agent loop's place in the composition root: its model, its tools and
//! what gives it the core's own tools.

use std::sync::Arc;

use anyhow::Context;
use jarvis_core::{
    AgentLoop, ConnectionLink, Memory, MemoryLink, PermissionGate, PluginLink, SettingsLink,
    ToolRegistry,
};
use jarvis_model::{LlamaClient, LlamaServerManager, LocalModel};
use jarvis_protocol::{ChatModel, ModelServer, SpeechJudge};

/// What gives the model its `settings.get`, `settings.set`,
/// `memory.remember`, `plugins.enable`, `connections.find`,
/// `connections.add` and `connections.link` once what answers them, made
/// after the loop, exists.
#[derive(Default)]
pub(super) struct Links {
    pub(super) settings: SettingsLink,
    pub(super) memory: MemoryLink,
    pub(super) plugins: PluginLink,
    pub(super) connections: ConnectionLink,
}

/// The agent loop on the local model, and its links.
pub(super) fn agent_loop(
    server: &Arc<LlamaServerManager>,
    registry: &Arc<ToolRegistry>,
    permissions: &PermissionGate,
    memory: &Arc<Memory>,
) -> anyhow::Result<(AgentLoop, Links, Arc<dyn SpeechJudge>)> {
    let model = Arc::new(LocalModel::new(
        LlamaClient::new().context("model client")?,
        Arc::clone(server) as Arc<dyn ModelServer>,
        jarvis_models::catalogue::advised_sampling,
    ));
    let links = Links::default();
    let chat: Arc<dyn ChatModel> = model.clone();
    let engine = AgentLoop::new(
        chat,
        Arc::clone(registry) as _,
        Arc::new(permissions.clone()),
    )
    .with_memory(Arc::clone(memory))
    .with_settings_tools(links.settings.clone())
    .with_memory_tool(links.memory.clone())
    .with_plugins_tool(links.plugins.clone())
    .with_connections_tool(links.connections.clone());
    let judge: Arc<dyn SpeechJudge> = model;
    Ok((engine, links, judge))
}
