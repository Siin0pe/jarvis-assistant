//! [`AgentLoop`]: the agent loop, Jarvis's own (ADR-0236), behind the
//! [`Engine`] trait (spec §6.2).

use std::sync::Arc;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::{self, BoxStream};
use jarvis_protocol::{
    AttachedServer, ChatModel, Engine, EngineError, EngineEvent, Lang, PluginEngineSpec, PluginId,
    PluginNoticeMessage, ProcessExit, RequestedAction, ServerHost, TextEmbedder, ToolResult,
    TurnContext,
};
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use crate::connections_tool::ConnectionLink;
use crate::memory::Memory;
use crate::memory_tool::MemoryLink;
use crate::plugins_tool::PluginLink;
use crate::settings_tool::SettingsLink;

mod attached;
mod calls;
mod earlier_ids;
mod given;
mod outside_turn;
mod ports;
mod prompt;
mod run;
mod tool_ids;

pub(crate) use attached::is_image;
pub(crate) use calls::error_result;
pub(crate) use prompt::{IMAGES_MAX, MAX_ARGUMENTS};
pub(crate) use run::TOOL_TIMEOUT;
mod skills;

pub use ports::{PlanFacts, PlanGate, RegisteredTool, Reviewed, ToolExecutor, Verdict};

/// Runs turns: asks the model, has every tool call reviewed by the gate,
/// runs the allowed ones, and gives the results back to the model until it
/// answers.
///
/// Guards (spec §6.2): 12 tool steps at most, then the model says what it
/// did and what is left, without tools; 30 s per tool call; an answer cut by
/// the model's length limit keeps its text, is said incomplete and runs none
/// of its tool calls; an answer with a malformed call (unknown tool,
/// arguments that are not a JSON object) runs none of them and gives the
/// model the reason, within the 12 steps; the calls of one answer are
/// reviewed together and run in order.
/// Cancelling stops the model request, the gate and the running tool, and
/// ends the stream with `Done { Interrupted }`.
pub struct AgentLoop {
    parts: run::Parts,
}

impl std::fmt::Debug for AgentLoop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentLoop").finish_non_exhaustive()
    }
}

impl AgentLoop {
    /// A loop on `model`, running the plugins' tools through `tools`, every
    /// call reviewed by `gate`.
    pub fn new(
        model: Arc<dyn ChatModel>,
        tools: Arc<dyn ToolExecutor>,
        gate: Arc<dyn PlanGate>,
    ) -> Self {
        Self {
            parts: run::Parts {
                model,
                tools,
                gate,
                skills: Arc::new(RwLock::new(skills::Skills::default())),
                call_names: Arc::default(),
                memory: None,
                settings: SettingsLink::default(),
                memory_tool: MemoryLink::default(),
                plugins_tool: PluginLink::default(),
                connections_tool: ConnectionLink::default(),
                closest: None,
            },
        }
    }

    /// The same loop, giving the model `settings.get` and `settings.set`
    /// once `link` is bound to what answers them.
    #[must_use]
    pub fn with_settings_tools(mut self, link: SettingsLink) -> Self {
        self.parts.settings = link;
        self
    }

    /// The same loop, recalling from `memory` the newest preferences and
    /// procedures to each turn, given to the model beside the request (EF-29,
    /// spec §6.2 step 1).
    #[must_use]
    pub fn with_memory(mut self, memory: Arc<Memory>) -> Self {
        self.parts.memory = Some(memory);
        self
    }

    /// The same loop, giving the model from the start the waiting tools that
    /// `embedder` finds close to the request (ADR-0236).
    #[must_use]
    pub fn with_tool_search(mut self, embedder: Arc<dyn TextEmbedder>) -> Self {
        self.parts.closest = Some(Arc::new(run::ClosestTools::new(embedder)));
        self
    }

    /// The same loop, giving the model `memory.remember` once `link` is
    /// bound to what keeps the preference.
    #[must_use]
    pub fn with_memory_tool(mut self, link: MemoryLink) -> Self {
        self.parts.memory_tool = link;
        self
    }

    /// The same loop, giving the model `plugins.enable` once `link` is bound
    /// to a host that has plugins.
    #[must_use]
    pub fn with_plugins_tool(mut self, link: PluginLink) -> Self {
        self.parts.plugins_tool = link;
        self
    }

    /// The same loop, giving the model `connections.add` once `link` is
    /// bound to the connection host.
    #[must_use]
    pub fn with_connections_tool(mut self, link: ConnectionLink) -> Self {
        self.parts.connections_tool = link;
        self
    }
}

/// Engine events waiting for the orchestrator, at most. Past that the loop
/// waits for it (backpressure), and the model's stream with it: a turn's
/// events never pile up in memory (Tokio's tutorial, "Backpressure and
/// bounded channels", whose channel between two tasks holds 32). At about
/// 30 text deltas a second, about one second of answer.
pub const ENGINE_EVENTS_KEPT: usize = 32;

#[async_trait]
impl Engine for AgentLoop {
    fn run_turn(
        &self,
        context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let (events, received) = mpsc::channel(ENGINE_EVENTS_KEPT);
        // In the caller's span: the orchestrator's `turn` span, so the
        // loop's and the tools' log lines carry the turn's id (ENF-10).
        tokio::spawn(run::run(self.parts.clone(), context, cancel, events).in_current_span());
        stream::unfold(received, |mut received| async move {
            received.recv().await.map(|event| (event, received))
        })
        .boxed()
    }

    async fn register(&self, mut plugin: PluginEngineSpec) -> Result<(), EngineError> {
        // Skills first, before starting anything: a plugin with an empty
        // skill is refused whole, never enabled half-way. Moved out of the
        // spec: the executor does not need them.
        let found = skills::from_docs(std::mem::take(&mut plugin.skills)).map_err(|reason| {
            EngineError::Skills {
                plugin_id: plugin.plugin_id.clone(),
                reason,
            }
        })?;
        self.parts.tools.register(&plugin).await?;
        // The executor read the tools; the gate takes them.
        let tools = std::mem::take(&mut plugin.tools);
        self.parts.gate.register(&plugin.plugin_id, tools);
        self.parts.skills.write().set(&plugin.plugin_id, found);
        Ok(())
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        self.parts.tools.unregister(plugin_id).await;
        self.parts.gate.unregister(plugin_id);
        self.parts.skills.write().remove(plugin_id);
    }

    async fn run_unseen(&self, action: &RequestedAction, lang: Lang) -> Option<ToolResult> {
        outside_turn::run(&self.parts, action, lang).await
    }

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        self.parts.tools.take_notices()
    }
}

/// The servers online of the connections (ADR-0238): their tools beside
/// the plugins', reviewed by the same gate.
#[async_trait]
impl ServerHost for AgentLoop {
    async fn attach(&self, server: AttachedServer) -> Result<(), EngineError> {
        self.parts
            .tools
            .attach(&server.owner, server.session)
            .await?;
        self.parts.gate.register(&server.owner, server.tools);
        Ok(())
    }

    async fn detach(&self, owner: &PluginId) {
        self.parts.tools.unregister(owner).await;
        self.parts.gate.unregister(owner);
    }

    async fn stopped(&self, owner: &PluginId) -> Option<ProcessExit> {
        self.parts.tools.stopped(owner).await
    }
}
