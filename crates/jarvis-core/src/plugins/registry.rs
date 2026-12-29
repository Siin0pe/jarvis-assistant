//! [`ToolRegistry`]: the tools of the enabled plugins, each run on the MCP
//! server that listed it (spec §6.2, DCD `ToolRegistry`).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use futures::future::{self, Either};
use jarvis_protocol::{
    CORE_TOOLS, CallObject, EngineError, Lang, McpLauncher, McpSession, NextEventRequest,
    PluginEngineSpec, PluginId, PluginNoticeMessage, ProcessExit, SaidResult, SaidTurn, Timestamp,
    ToolCall, ToolResult, TurnId, UpcomingItem,
};
use parking_lot::{Mutex, RwLock};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::agent::{RegisteredTool, ToolExecutor, error_result};
use crate::permissions::ObjectReader;
use crate::upcoming::UpcomingReader;

/// Plugin notices waiting for the core, at most; a notice past them is
/// dropped and logged by the MCP client ([ADR-0029]; the
/// mock's 64, proposed). A notice is a human-scale message: far fewer come
/// in the time the core takes to read one.
///
/// [ADR-0029]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0029-bounded-engine-queues.md
pub const PLUGIN_NOTICES_KEPT: usize = 64;

/// The MCP servers of one enabled plugin.
struct Hosted {
    sessions: Vec<Arc<dyn McpSession>>,
    /// Each tool's server, an index in `sessions`.
    tools: HashMap<String, usize>,
    /// The tools as the model sees them, core tools left out (ADR-0015),
    /// built once at the start.
    listed: Vec<RegisteredTool>,
    /// Fired when the plugin is unregistered, before its servers stop: its
    /// watcher then knows the stop was asked for.
    removed: CancellationToken,
}

impl Hosted {
    async fn stop(&self) {
        self.removed.cancel();
        stop_all(&self.sessions).await;
    }
}

/// Stops `sessions`' servers, all at once.
async fn stop_all(sessions: &[Arc<dyn McpSession>]) {
    future::join_all(sessions.iter().map(|session| session.stop())).await;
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

    /// Keeps `hosted` as `plugin_id`'s servers, in place of any it had, and
    /// stops the replaced ones; refuses it, stopped, when another owner
    /// already has one of its tool names: a call names its tool, and two
    /// owners of one name would make the gate's rule ambiguous.
    async fn insert(
        &self,
        plugin_id: &PluginId,
        hosted: Hosted,
        server: String,
    ) -> Result<(), EngineError> {
        let hosted = Arc::new(hosted);
        let mut taken = None;
        let mut previous = None;
        {
            let mut plugins = self.plugins.write();
            for (other, registered) in plugins.iter() {
                if other == plugin_id {
                    continue;
                }
                if let Some(name) = hosted
                    .tools
                    .keys()
                    .find(|name| registered.tools.contains_key(*name))
                {
                    taken = Some((other.clone(), name.clone()));
                    break;
                }
            }
            if taken.is_none() {
                previous = plugins.insert(plugin_id.clone(), Arc::clone(&hosted));
            }
        }
        if let Some((other, name)) = taken {
            hosted.stop().await;
            return Err(EngineError::Mcp {
                plugin_id: plugin_id.clone(),
                name: server,
                reason: format!("the tool {name} is already the plugin {other}'s"),
            });
        }
        if let Some(previous) = previous {
            previous.stop().await;
        }
        Ok(())
    }

    /// Starts `plugin`'s servers one after the other; on a failure, stops
    /// those already started. Cancel safe: a session dropped before it is
    /// kept stops its server.
    async fn start_all(&self, plugin: &PluginEngineSpec) -> Result<Hosted, EngineError> {
        let mut sessions: Vec<Arc<dyn McpSession>> = Vec::new();
        let mut tools = HashMap::new();
        let mut listed = Vec::new();
        for server in &plugin.servers {
            let started = self
                .launcher
                .start(&plugin.plugin_id, server, self.notices.clone())
                .await;
            let session: Arc<dyn McpSession> = match started {
                Ok(session) => Arc::from(session),
                Err(err) => {
                    stop_all(&sessions).await;
                    return Err(err);
                }
            };
            for spec in session.tools() {
                if CORE_TOOLS.contains(&spec.name.as_str()) {
                    // The loop ignores it too (ADR-0015).
                    continue;
                }
                if let Some(other) = tools.insert(spec.name.clone(), sessions.len()) {
                    let reason = if other == sessions.len() {
                        format!("the server lists the tool {} twice", spec.name)
                    } else {
                        format!("two servers list the tool {}", spec.name)
                    };
                    sessions.push(session);
                    stop_all(&sessions).await;
                    return Err(EngineError::Mcp {
                        plugin_id: plugin.plugin_id.clone(),
                        name: server.name.clone(),
                        reason,
                    });
                }
                listed.push(RegisteredTool {
                    plugin_id: plugin.plugin_id.clone(),
                    spec: spec.clone(),
                });
            }
            sessions.push(session);
        }
        Ok(Hosted {
            sessions,
            tools,
            listed,
            removed: CancellationToken::new(),
        })
    }
}

#[async_trait]
impl ToolExecutor for ToolRegistry {
    async fn tools(&self) -> Vec<RegisteredTool> {
        let mut tools: Vec<RegisteredTool> = self
            .plugins
            .read()
            .values()
            .flat_map(|hosted| hosted.listed.iter().cloned())
            .collect();
        // A stable order: the prompt, and so the model's cache, do not change
        // from one turn to the next.
        tools.sort_by(|a, b| a.spec.name.cmp(&b.spec.name));
        tools
    }

    async fn call(
        &self,
        turn_id: &TurnId,
        lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        self.call_with_said(turn_id, lang, &[], call, cancel)
            .await
            .result
    }

    async fn call_with_said(
        &self,
        turn_id: &TurnId,
        lang: Lang,
        said: &[SaidTurn],
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> SaidResult {
        let hosted = self.plugins.read().get(&call.plugin_id).cloned();
        let Some(hosted) = hosted else {
            return error_result(
                &call.id,
                &format!("the plugin {} is not enabled", call.plugin_id),
            )
            .into();
        };
        let Some(&index) = hosted.tools.get(&call.tool) else {
            return error_result(
                &call.id,
                &format!("the plugin {} has no tool {}", call.plugin_id, call.tool),
            )
            .into();
        };
        hosted.sessions[index]
            .call_with_said(turn_id, lang, said, call, cancel)
            .await
    }

    async fn register(&self, plugin: &PluginEngineSpec) -> Result<(), EngineError> {
        let hosted = self.start_all(plugin).await?;
        let server = plugin
            .servers
            .first()
            .map_or_default(|server| server.name.clone());
        self.insert(&plugin.plugin_id, hosted, server).await
    }

    async fn attach(
        &self,
        owner: &PluginId,
        session: Box<dyn McpSession>,
    ) -> Result<(), EngineError> {
        let session: Arc<dyn McpSession> = Arc::from(session);
        let mut tools = HashMap::new();
        let mut listed = Vec::new();
        for spec in session.tools() {
            if CORE_TOOLS.contains(&spec.name.as_str()) {
                continue;
            }
            if tools.insert(spec.name.clone(), 0).is_some() {
                session.stop().await;
                return Err(EngineError::Mcp {
                    plugin_id: owner.clone(),
                    name: owner.to_string(),
                    reason: format!("the server lists the tool {} twice", spec.name),
                });
            }
            listed.push(RegisteredTool {
                plugin_id: owner.clone(),
                spec: spec.clone(),
            });
        }
        let server = owner.to_string();
        let hosted = Hosted {
            sessions: vec![session],
            tools,
            listed,
            removed: CancellationToken::new(),
        };
        self.insert(owner, hosted, server).await
    }

    async fn stopped(&self, plugin_id: &PluginId) -> Option<ProcessExit> {
        ToolRegistry::stopped(self, plugin_id).await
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

#[async_trait]
impl ObjectReader for ToolRegistry {
    fn lookup_tool(&self, call: &ToolCall) -> Option<&'static str> {
        let plugins = self.plugins.read();
        let hosted = plugins.get(&call.plugin_id)?;
        let &index = hosted.tools.get(&call.tool)?;
        hosted.sessions[index].object_tool(call)
    }

    async fn object(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> CallObject {
        let session = {
            let plugins = self.plugins.read();
            let Some(hosted) = plugins.get(&call.plugin_id) else {
                return CallObject::Unneeded;
            };
            let Some(&index) = hosted.tools.get(&call.tool) else {
                return CallObject::Unneeded;
            };
            Arc::clone(&hosted.sessions[index])
        };
        session.object(turn_id, call, cancel).await
    }
}

#[async_trait]
impl UpcomingReader for ToolRegistry {
    fn upcoming_requests(&self) -> Vec<(PluginId, NextEventRequest)> {
        let plugins = self.plugins.read();
        let mut found = Vec::new();
        for (owner, hosted) in plugins.iter() {
            if let Some(request) = hosted
                .sessions
                .iter()
                .find_map(|session| session.next_event_request())
            {
                found.push((owner.clone(), request));
            }
        }
        found
    }

    fn upcoming_request(&self, owner: &PluginId) -> Option<NextEventRequest> {
        let plugins = self.plugins.read();
        let hosted = plugins.get(owner)?;
        hosted
            .sessions
            .iter()
            .find_map(|session| session.next_event_request())
    }

    async fn next_event(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<UpcomingItem> {
        let session = {
            let plugins = self.plugins.read();
            let hosted = plugins.get(&call.plugin_id)?;
            let &index = hosted.tools.get(&call.tool)?;
            Arc::clone(&hosted.sessions[index])
        };
        session.next_event(call, now, cancel).await
    }
}
