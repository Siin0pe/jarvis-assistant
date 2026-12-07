//! One running MCP server: its tools, its calls, and the task that watches
//! its process.

use async_trait::async_trait;
use jarvis_process::Child;
use jarvis_protocol::{McpExit, McpSession, PluginId, ToolCall, ToolResult, ToolSpec, TurnId};
use rmcp::Peer;
use rmcp::service::{RoleClient, RunningService};
use tokio::sync::watch;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::notices::Notices;
use crate::{convert, describe};

/// What [`McpExit::status`] says after [`McpSession::stop`].
const STOPPED: &str = "stopped";

/// A plugin's MCP server, reached through `rmcp`.
pub(crate) struct RmcpSession {
    plugin_id: PluginId,
    server: String,
    tools: Vec<ToolSpec>,
    /// Sends the requests; usable from several calls at once.
    peer: Peer<RoleClient>,
    /// Set once by the watching task, when the server stopped.
    exit: watch::Receiver<Option<McpExit>>,
    /// Asks the watching task to stop the server.
    stop: CancellationToken,
    /// Cancels `stop` when the session is dropped: no server outlives its
    /// session.
    _stop_on_drop: DropGuard,
}

impl RmcpSession {
    /// Watches `child`, serving `service`, until it stops or `stop` fires.
    pub(crate) fn run(
        plugin_id: PluginId,
        server: String,
        tools: Vec<ToolSpec>,
        child: Child,
        service: RunningService<RoleClient, Notices>,
        stop: CancellationToken,
    ) -> Self {
        let (exit_sender, exit) = watch::channel(None);
        let peer = service.peer().clone();
        tokio::spawn(watch_server(
            plugin_id.clone(),
            server.clone(),
            child,
            service,
            stop.clone(),
            exit_sender,
        ));
        Self {
            plugin_id,
            server,
            tools,
            peer,
            exit,
            _stop_on_drop: stop.clone().drop_guard(),
            stop,
        }
    }
}

/// Waits until the process exits, the connection closes, or `stop` fires
/// (which closes the connection), then makes sure the process is gone and
/// publishes how the server stopped.
async fn watch_server(
    plugin_id: PluginId,
    server: String,
    mut child: Child,
    service: RunningService<RoleClient, Notices>,
    stop: CancellationToken,
    exit: watch::Sender<Option<McpExit>>,
) {
    let closed = service.waiting();
    tokio::pin!(closed);
    let ended = tokio::select! {
        ended = child.wait() => {
            // A server asked to stop exits on the closed input, sometimes
            // before the connection's task ends: still a stop.
            if stop.is_cancelled() {
                McpExit { status: STOPPED.to_owned(), last_error_line: ended.last_error_line }
            } else {
                tracing::warn!(plugin_id = %plugin_id, server = %server, status = %ended.status, "plugin server exited");
                McpExit { status: ended.status, last_error_line: ended.last_error_line }
            }
        }
        quit = &mut closed => {
            let stopped = stop.is_cancelled();
            if !stopped {
                tracing::warn!(plugin_id = %plugin_id, server = %server, reason = ?quit, "plugin server closed the connection");
            }
            if let Err(err) = child.kill().await {
                tracing::warn!(plugin_id = %plugin_id, server = %server, error = %err, "could not kill the plugin server");
            }
            let ended = child.wait().await;
            let status = if stopped {
                STOPPED.to_owned()
            } else {
                format!("closed the connection, then {}", ended.status)
            };
            McpExit { status, last_error_line: ended.last_error_line }
        }
    };
    // Closes the connection if the process died first.
    stop.cancel();
    exit.send_replace(Some(ended));
}

#[async_trait]
impl McpSession for RmcpSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    async fn call(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        let params = match convert::call_params(turn_id, call) {
            Ok(params) => params,
            Err(reason) => return convert::error_result(&call.id, reason),
        };
        tokio::select! {
            // Dropping the request tells the server (`notifications/cancelled`).
            () = cancel.cancelled() => convert::error_result(&call.id, "the call was cancelled"),
            result = self.peer.call_tool(params) => match result {
                Ok(result) => convert::tool_result(&call.id, result),
                Err(err) => {
                    // The log names the failure; the model, which reads the
                    // plugin's output anyway, gets its words.
                    let failure = describe::request(&err);
                    tracing::warn!(plugin_id = %self.plugin_id, server = %self.server, tool = %call.tool, failure, "plugin tool call failed");
                    convert::error_result(&call.id, format!("the plugin did not answer: {err}"))
                }
            },
        }
    }

    async fn stopped(&self) -> McpExit {
        let mut exit = self.exit.clone();
        match exit.wait_for(Option::is_some).await {
            Ok(ended) => ended.clone().unwrap_or_else(lost),
            // The watching task ended without saying how: it panicked.
            Err(_task_gone) => lost(),
        }
    }

    async fn stop(&self) {
        self.stop.cancel();
        self.stopped().await;
    }
}

/// How a server whose watching task vanished stopped, as far as anyone can
/// tell.
fn lost() -> McpExit {
    McpExit {
        status: "the plugin server's watcher ended".to_owned(),
        last_error_line: None,
    }
}
