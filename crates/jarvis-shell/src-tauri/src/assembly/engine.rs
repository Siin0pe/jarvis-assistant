//! The agent loop's place in the composition root: its model, its tools and
//! what gives it the core's own tools.

use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use jarvis_core::{
    AgentLoop, ConnectionLink, Memory, MemoryLink, PermissionGate, PluginLink, SettingsLink,
    ToolRegistry,
};
use jarvis_model::{
    Launcher, LlamaClient, LlamaServerConfig, LlamaServerManager, LocalEmbedder, LocalModel,
};
use jarvis_models::Manifest;
use jarvis_protocol::{ChatModel, ModelServer, SpeechJudge, TextEmbedder};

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

/// The search for the tools close to a request, on a server of its own;
/// `None` when `manifest` names no model for it.
pub(super) fn tool_search(
    manifest: &Manifest,
    program: &Path,
    models_dir: &Path,
    launcher: Arc<dyn Launcher>,
) -> anyhow::Result<Option<Arc<LocalEmbedder>>> {
    let Some((model_id, file)) = jarvis_models::catalogue::tool_search_model(manifest) else {
        return Ok(None);
    };
    let config = LlamaServerConfig::new(program, models_dir);
    let embedder = LocalEmbedder::new(config, launcher, model_id, file).context("tools' search")?;
    Ok(Some(Arc::new(embedder)))
}

/// The agent loop on the local model, and its links.
pub(super) fn agent_loop(
    server: &Arc<LlamaServerManager>,
    tool_search: Option<&Arc<LocalEmbedder>>,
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
    let mut engine = AgentLoop::new(
        chat,
        Arc::clone(registry) as _,
        Arc::new(permissions.clone()),
    )
    .with_memory(Arc::clone(memory))
    .with_settings_tools(links.settings.clone())
    .with_memory_tool(links.memory.clone())
    .with_plugins_tool(links.plugins.clone())
    .with_connections_tool(links.connections.clone());
    if let Some(tool_search) = tool_search {
        engine = engine.with_tool_search(Arc::clone(tool_search) as Arc<dyn TextEmbedder>);
    }
    let judge: Arc<dyn SpeechJudge> = model;
    Ok((engine, links, judge))
}
