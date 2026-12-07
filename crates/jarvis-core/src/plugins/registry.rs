//! [`ToolRegistry`]: the tools of the enabled plugins, each run on the MCP
//! server that listed it (spec §6.2, DCD `ToolRegistry`).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use futures::future::{self, Either};
use jarvis_protocol::{
    CORE_TOOLS, EngineError, McpLauncher, McpSession, PluginEngineSpec, PluginId,
    PluginNoticeMessage, ProcessExit, ToolCall, ToolContent, ToolResult, TurnId,
};
use parking_lot::{Mutex, RwLock};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::agent::{RegisteredTool, ToolExecutor};

/// Plugin notices waiting for the core, at most; a notice past them is
/// dropped and logged by the MCP client ([ADR-0029], proposed in JAR-7: the
/// mock's 64, to confirm). A notice is a human-scale message: far fewer come
/// in the time the core takes to read one.
///
/// [ADR-0029]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0029-bounded-engine-queues.md
pub const PLUGIN_NOTICES_KEPT: usize = 64;

/// The MCP servers of one enabled plugin.
struct Hosted {
    sessions: Vec<Arc<dyn McpSession>>,
    /// Each tool's server, an index in `sessions`.
    tools: HashMap<String, usize>,
    /// Fired when the plugin is unregistered, before its servers stop: its
    /// watcher then knows the stop was asked for.
    removed: CancellationToken,
}

impl Hosted {
    /// The plugin's tools, as the model sees them.
    fn registered(&self, plugin_id: &PluginId) -> impl Iterator<Item = RegisteredTool> {
        self.sessions.iter().flat_map(move |session| {
            session.tools().iter().map(move |spec| RegisteredTool {
                plugin_id: plugin_id.clone(),
                spec: spec.clone(),
            })
        })
    }

    async fn stop(&self) {
        self.removed.cancel();
        future::join_all(self.sessions.iter().map(|session| session.stop())).await;
    }
}

/// Runs the plugins' tools on their MCP servers, started through an
/// [`McpLauncher`] (ADR-0046). The agent loop reaches it as its
/// [`ToolExecutor`]; the plugin host watches its servers with
/// [`stopped`](Self::stopped).
pub struct ToolRegistry {
    launcher: Arc<dyn McpLauncher>,
    plugins: RwLock<HashMap<PluginId, Arc<Hosted>>>,
    notices: mpsc::Sender<(PluginId, PluginNoticeMessage)>,
    received: Mutex<Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>>>,
}

impl std::fmt::Debug for ToolRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolRegistry")
            .field("plugins", &self.plugins.read().keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl ToolRegistry {
    /// A registry with no plugin, starting servers through `launcher`.
    pub fn new(launcher: Arc<dyn McpLauncher>) -> Self {
        let (notices, received) = mpsc::channel(PLUGIN_NOTICES_KEPT);
        Self {
            launcher,
            plugins: RwLock::new(HashMap::new()),
            notices,
            received: Mutex::new(Some(received)),
        }
    }

    /// Waits until one of `plugin_id`'s servers stops on its own (a crash,
    /// an exit, a closed connection) and says how. `None` once the plugin
    /// is unregistered, or when it is not registered: a stop that was asked
    /// for is not a crash.
    pub async fn stopped(&self, plugin_id: &PluginId) -> Option<ProcessExit> {
        let hosted = self.plugins.read().get(plugin_id).cloned()?;
        if hosted.sessions.is_empty() {
            hosted.removed.cancelled().await;
            return None;
        }
        let exits = future::select_all(hosted.sessions.iter().map(|session| session.stopped()));
        let removed = std::pin::pin!(hosted.removed.cancelled());
        match future::select(removed, exits).await {
            Either::Left(((), _)) => None,
            // Asked to stop while the exit came in: not a crash either.
            Either::Right(_) if hosted.removed.is_cancelled() => None,
            Either::Right(((exit, _, _), _)) => Some(exit),
        }
    }

    /// Starts `plugin`'s servers one after the other; on a failure, stops
    /// those already started. Cancel safe: a session dropped before it is
    /// kept stops its server.
    async fn start_all(&self, plugin: &PluginEngineSpec) -> Result<Hosted, EngineError> {
        let mut sessions: Vec<Arc<dyn McpSession>> = Vec::new();
        let mut tools = HashMap::new();
        for server in &plugin.servers {
            let started = self
                .launcher
                .start(&plugin.plugin_id, server, self.notices.clone())
                .await;
            let session: Arc<dyn McpSession> = match started {
                Ok(session) => Arc::from(session),
                Err(err) => {
                    future::join_all(sessions.iter().map(|session| session.stop())).await;
                    return Err(err);
                }
            };
            for spec in session.tools() {
                if CORE_TOOLS.contains(&spec.name.as_str()) {
                    // The loop ignores it too (ADR-0015).
                    continue;
                }
                if let Some(other) = tools.insert(spec.name.clone(), sessions.len()) {
                    future::join_all(sessions.iter().map(|session| session.stop())).await;
                    session.stop().await;
                    let reason = if other == sessions.len() {
                        format!("the server lists the tool {} twice", spec.name)
                    } else {
                        format!("two servers list the tool {}", spec.name)
                    };
                    return Err(EngineError::Mcp {
                        plugin_id: plugin.plugin_id.clone(),
                        name: server.name.clone(),
                        reason,
                    });
                }
            }
            sessions.push(session);
        }
        Ok(Hosted {
            sessions,
            tools,
            removed: CancellationToken::new(),
        })
    }
}

#[async_trait]
impl ToolExecutor for ToolRegistry {
    async fn tools(&self) -> Vec<RegisteredTool> {
        let plugins = self.plugins.read().clone();
        let mut tools: Vec<RegisteredTool> = plugins
            .iter()
            .flat_map(|(plugin_id, hosted)| hosted.registered(plugin_id).collect::<Vec<_>>())
            .filter(|tool| !CORE_TOOLS.contains(&tool.spec.name.as_str()))
            .collect();
        // A stable order: the prompt, and so the model's cache, do not change
        // from one turn to the next.
        tools.sort_by(|a, b| a.spec.name.cmp(&b.spec.name));
        tools
    }

    async fn call(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        let hosted = self.plugins.read().get(&call.plugin_id).cloned();
        let Some(hosted) = hosted else {
            return error_result(
                call,
                format!("the plugin {} is not enabled", call.plugin_id),
            );
        };
        let Some(&index) = hosted.tools.get(&call.tool) else {
            return error_result(
                call,
                format!("the plugin {} has no tool {}", call.plugin_id, call.tool),
            );
        };
        hosted.sessions[index].call(turn_id, call, cancel).await
    }

    async fn register(&self, plugin: &PluginEngineSpec) -> Result<(), EngineError> {
        let hosted = Arc::new(self.start_all(plugin).await?);
        let inserted = {
            let mut plugins = self.plugins.write();
            let taken = plugins.iter().find_map(|(other, registered)| {
                (other != &plugin.plugin_id)
                    .then(|| {
                        hosted
                            .tools
                            .keys()
                            .find(|name| registered.tools.contains_key(*name))
                    })
                    .flatten()
                    .map(|name| (other.clone(), name.clone()))
            });
            match taken {
                Some(taken) => Err(taken),
                None => Ok(plugins.insert(plugin.plugin_id.clone(), Arc::clone(&hosted))),
            }
        };
        let previous = match inserted {
            Ok(previous) => previous,
            Err((other, name)) => {
                hosted.stop().await;
                return Err(EngineError::Mcp {
                    plugin_id: plugin.plugin_id.clone(),
                    name: plugin
                        .servers
                        .first()
                        .map(|server| server.name.clone())
                        .unwrap_or_default(),
                    reason: format!("the tool {name} is already the plugin {other}'s"),
                });
            }
        };
        if let Some(previous) = previous {
            previous.stop().await;
        }
        Ok(())
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        let removed = self.plugins.write().remove(plugin_id);
        if let Some(hosted) = removed {
            hosted.stop().await;
        }
    }

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        self.received.lock().take()
    }
}

fn error_result(call: &ToolCall, text: String) -> ToolResult {
    ToolResult {
        call_id: call.id.clone(),
        content: vec![ToolContent::Text { text }],
        is_error: true,
        undo: None,
    }
}
