//! Jarvis plugin servers (spec §6.4, ADR-0004): starts a plugin's MCP server
//! as a child process and talks to it over its standard input and output
//! with [`rmcp`], the official Rust MCP SDK.
//!
//! [`StdioLauncher`] implements the [`McpLauncher`] port of
//! `jarvis-protocol`; the core's tool registry drives it. The server
//! dies with Jarvis, with every process it starts (`jarvis-process`).
//!
//! [`HttpConnector`] implements the [`McpConnector`](jarvis_protocol::McpConnector)
//! port for the connections (ADR-0102): MCP servers online, reached over
//! Streamable HTTP, signed in to with the authorization of the MCP
//! specification, their tokens in the system credential store.
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> Result<(), jarvis_protocol::EngineError> {
//! use jarvis_plugins::StdioLauncher;
//! use jarvis_protocol::{McpLauncher, McpServerSpec, PluginId};
//! use tokio::sync::mpsc;
//!
//! let (notices, _received) = mpsc::channel(64);
//! let server = McpServerSpec {
//!     name: "echo".to_owned(),
//!     command: "jarvis-echo".to_owned(),
//!     args: Vec::new(),
//!     env: Vec::new(),
//!     accounts: None,
//!     prepare_cards: false,
//!     home_read: None,
//! };
//! let session = StdioLauncher
//!     .start(&PluginId::new("jarvis.echo"), &server, notices)
//!     .await?;
//! println!("{} tools", session.tools().len());
//! session.stop().await;
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
use async_trait::async_trait;
use jarvis_process::{Child, Pipes, Program};
use jarvis_protocol::{
    EngineError, McpLauncher, McpServerSpec, McpSession, NoticeSender, PluginId,
};
use rmcp::ServiceExt;
use tokio_util::sync::CancellationToken;

mod connection;
mod convert;
mod describe;
mod notices;
mod object_lookup;
mod offered;
mod prepared;
mod session;
#[cfg(feature = "test-support")]
pub mod test_support;
mod texts;

pub use connection::{
    AUTHORIZATION_WAIT, AccountLookup, Browser, CLIENT_METADATA_URL, CLIENT_NAME, HttpConnector,
    McpRegistry, RegisteredClient, RegisteredServer, SystemBrowser, known_services,
};
use notices::Notices;
pub use object_lookup::{ObjectCards, ObjectLookup};
pub use offered::{Kept, Offered, Reworded, Translated};
use session::RmcpSession;
pub use session::{HomeLineReader, PLUGIN_EXIT_GRACE};

/// Starts each MCP server as a child process and speaks MCP over its
/// standard input and output (the stdio transport).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct StdioLauncher;

#[async_trait]
impl McpLauncher for StdioLauncher {
    async fn start(
        &self,
        plugin_id: &PluginId,
        server: &McpServerSpec,
        notices: NoticeSender,
    ) -> Result<Box<dyn McpSession>, EngineError> {
        // Copies, here and below: the trait lends the id and the spec.
        let failed = |reason: String| EngineError::Mcp {
            plugin_id: plugin_id.clone(),
            name: server.name.clone(),
            reason,
        };
        let program = Program {
            path: server.command.clone().into(),
            args: server.args.iter().map(Into::into).collect(),
            env: server
                .env
                .iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
            environment: jarvis_process::Environment::Inherited,
        };
        // Cancel safe from here on: dropping `child` kills the process.
        let mut child = Child::spawn(program, Pipes::Stdio)
            .await
            .map_err(|err| failed(format!("cannot start: {err}")))?;
        let (Some(stdin), Some(stdout)) = (child.take_stdin(), child.take_stdout()) else {
            return Err(failed("its standard input or output is missing".to_owned()));
        };
        let stop = CancellationToken::new();
        let service = Notices::new(plugin_id.clone(), notices)
            // A child token: rmcp cancels its own when the connection ends, and
            // `stop` must tell only a stop Jarvis asked for.
            .serve_with_ct((stdout, stdin), stop.child_token())
            .await
            .map_err(|err| failed(describe::initialization(&err)))?;
        let tools = service
            .peer()
            .list_all_tools()
            .await
            .map_err(|err| failed(format!("tools/list failed: {}", describe::request(&err))))?;
        let tools = tools.into_iter().map(convert::tool_spec).collect();
        tracing::info!(plugin_id = %plugin_id, server = %server.name, "plugin server started");
        Ok(Box::new(
            RmcpSession::run(
                plugin_id.clone(),
                server.name.clone(),
                tools,
                Some(child),
                service,
                stop,
            )
            .with_accounts(server.accounts.clone())
            .with_prepare_cards(server.prepare_cards)
            .with_home_read(server.home_read.clone()),
        ))
    }
}
