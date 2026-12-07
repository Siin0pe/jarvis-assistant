//! The plugins' MCP servers, as the core's tool registry sees them (JAR-7,
//! ADR-0004): a port the adapter crate `jarvis-plugins` implements with
//! `rmcp`, each server a child process reached over its standard input and
//! output.
//!
//! The core starts and stops no process itself (ADR-0023): its tool registry
//! asks an [`McpLauncher`] for a server, then calls its tools and watches it
//! through the [`McpSession`] it gets back.

use async_trait::async_trait;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::ids::{PluginId, TurnId};
use crate::process::ProcessExit;
use crate::tool::{ToolCall, ToolResult, ToolSpec};
use crate::traits::{EngineError, McpServerSpec, PluginNoticeMessage};

/// Where a plugin's notices go: the core reads them one at a time. Bounded,
/// as a plugin is another process and may send without end (ADR-0029).
pub type NoticeSender = mpsc::Sender<(PluginId, PluginNoticeMessage)>;

/// Starts the MCP servers of the plugins.
#[async_trait]
pub trait McpLauncher: Send + Sync {
    /// Starts `server`, one of `plugin_id`'s, completes MCP's initialization
    /// and lists its tools.
    ///
    /// The notices the server sends go to `notices` with `try_send`: one past
    /// the queue's capacity is dropped and logged, so a plugin can never
    /// make Jarvis wait or grow its memory (ADR-0029).
    ///
    /// Cancel safe: a start the caller stops waiting for leaves no process
    /// behind. The launcher sets no time limit; the caller does.
    ///
    /// # Errors
    ///
    /// [`EngineError::Mcp`] when the process cannot start, or the server does
    /// not complete the initialization or the tool list.
    async fn start(
        &self,
        plugin_id: &PluginId,
        server: &McpServerSpec,
        notices: NoticeSender,
    ) -> Result<Box<dyn McpSession>, EngineError>;
}

/// One running MCP server of a plugin.
#[async_trait]
pub trait McpSession: Send + Sync {
    /// The tools the server listed when it started.
    fn tools(&self) -> &[ToolSpec];

    /// Calls `call.tool` with `call.arguments`, the turn's id in
    /// `_meta["jarvis/turnId"]` ([`crate::MCP_META_TURN_ID`], ENF-10).
    ///
    /// When `cancel` fires, the server is told (`notifications/cancelled`)
    /// and the call returns at once, with an error result. A server that
    /// stops during the call, or had stopped, gives an error result too: a
    /// call always gets an answer the model can read.
    async fn call(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult;

    /// Waits until the server stops, and says how. A server stops on its
    /// own when its process exits or crashes, or when it closes its output;
    /// it also stops after [`stop`](Self::stop). Every caller gets the same
    /// answer, and a caller that comes after the stop gets it at once.
    /// Cancel safe.
    async fn stopped(&self) -> ProcessExit;

    /// Stops the server: closes the connection, kills the process and every
    /// process it started, and waits until it is gone. Stopping a server
    /// that already stopped does nothing.
    async fn stop(&self);
}
