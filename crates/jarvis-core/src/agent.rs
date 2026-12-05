//! [`AgentLoop`]: the agent loop, Jarvis's own (ADR-0003), behind the
//! [`Engine`] trait (spec §6.2).

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::{self, BoxStream};
use jarvis_protocol::{
    ChatModel, Engine, EngineError, EngineEvent, PluginEngineSpec, PluginId, PluginNoticeMessage,
    TurnContext,
};
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

mod builtin_only;
mod calls;
mod ports;
mod prompt;
mod run;
mod skills;

pub use builtin_only::{CoreToolsOnly, NoPlugins};
pub use ports::{PlanGate, RegisteredTool, Reviewed, ToolExecutor, Verdict};

/// Runs turns: asks the model, has every tool call reviewed by the gate,
/// runs the allowed ones, and gives the results back to the model until it
/// answers.
///
/// Guards (spec §6.2): 12 tool steps at most, then the model says what it
/// did and what is left, without tools; 30 s per tool call; one new try per
/// turn after a malformed call (unknown tool, arguments that are not a JSON
/// object), then the turn fails; the calls of one answer are reviewed
/// together and run in order. Cancelling stops the model request, the gate
/// and the running tool, and ends the stream with `Done { Interrupted }`.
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
            },
        }
    }
}

#[async_trait]
impl Engine for AgentLoop {
    fn run_turn(
        &self,
        context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let (events, received) = mpsc::unbounded_channel();
        // In the caller's span: the orchestrator's `turn` span, so the
        // loop's and the tools' log lines carry the turn's id (ENF-10).
        tokio::spawn(run::run(self.parts.clone(), context, cancel, events).in_current_span());
        stream::unfold(received, |mut received| async move {
            received.recv().await.map(|event| (event, received))
        })
        .boxed()
    }

    async fn register(&self, plugin: PluginEngineSpec) -> Result<(), EngineError> {
        // Skills first, before starting anything: a plugin whose skills
        // cannot be read is refused whole, never enabled half-way. Read
        // before taking the lock, so a turn never waits for files.
        let found =
            match &plugin.skills_dir {
                Some(dir) => skills::read_skills(Path::new(dir)).await.map_err(|err| {
                    EngineError::Skills {
                        plugin_id: plugin.plugin_id.clone(),
                        reason: err.to_string(),
                    }
                })?,
                None => Vec::new(),
            };
        self.parts.tools.register(&plugin).await?;
        self.parts.skills.write().set(&plugin.plugin_id, found);
        Ok(())
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        self.parts.tools.unregister(plugin_id).await;
        self.parts.skills.write().remove(plugin_id);
    }

    fn take_notices(&self) -> Option<mpsc::UnboundedReceiver<(PluginId, PluginNoticeMessage)>> {
        self.parts.tools.take_notices()
    }
}
