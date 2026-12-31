//! The plugins' MCP servers, as the core's tool registry sees them
//! (ADR-0004): a port the adapter crate `jarvis-plugins` implements with
//! `rmcp`, each server a child process reached over its standard input and
//! output.
//!
//! The core starts and stops no process itself (ADR-0023): its tool registry
//! asks an [`McpLauncher`] for a server, then calls its tools and watches it
//! through the [`McpSession`] it gets back.

use std::fmt;

use async_trait::async_trait;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::connection::AccountAddress;
use crate::home::HomeLineSource;
use crate::ids::{PluginId, TurnId};
use crate::plugin::ToolPolicy;
use crate::process::ProcessExit;
use crate::said::{SaidResult, SaidTurn};
use crate::tool::{ToolCall, ToolResult, ToolSpec};
use crate::traits::{EngineError, McpServerSpec, PluginNoticeMessage};
use crate::voice::Lang;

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

/// The object a tool call acts on, read from its server before the
/// permission gate shows its card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallObject {
    /// This call does not need an object name from the server.
    Unneeded,
    /// The object's name as the server gave it.
    Named(String),
    /// The object could not be named (missing id, lookup failed, cancelled or
    /// refused): the gate refuses the step.
    Unknown,
}

/// What kind of object a lookup tool names, so that the gate can say which
/// one it could not name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    /// A file of a drive.
    File,
    /// A spreadsheet.
    Spreadsheet,
    /// A text document.
    Document,
    /// A slide presentation.
    Presentation,
}

/// The tool that reads the name of the object a call acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectTool {
    /// The server tool to call.
    pub name: String,
    /// What it names.
    pub kind: ObjectKind,
}

/// Why a session refuses a call, as the model reads it, and when the
/// permission gate applies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallRefusal {
    /// Refused whether or not a card asks: « Toujours » does not let it
    /// through (ADR-0146, ADR-0148).
    Always(String),
    /// Refused only where a card would ask, before the object is read: the
    /// card could not show the whole call (ADR-0145).
    BeforeCard(String),
}

/// What a session prepared for a call: its refusal, its card and the tool
/// that names the object it acts on, when it declared them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    /// Why the call is refused, when the session refuses it.
    pub refusal: Option<CallRefusal>,
    /// The card the session worded, when it worded one.
    pub card: Option<CallCard>,
    /// The lookup tool that names the object the card shows, when one is
    /// needed.
    pub lookup: Option<ObjectTool>,
}

/// The hidden tool a plugin that declares `prepareCards` answers: its card,
/// its refusal, its lookup tool, the name of an object or its home line.
pub const PLUGIN_PREPARE_TOOL: &str = "jarvis.prepare";

/// What a card says of a call, as its session words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallCard {
    /// The card's sentence, which Jarvis also says.
    pub title: String,
    /// The block under it.
    pub detail: CardDetail,
}

/// The detail block of a [`CallCard`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardDetail {
    /// No block.
    Empty,
    /// This text.
    Text(String),
    /// Every argument of the call, written by the permission gate.
    EveryArgument,
}

/// One running MCP server of a plugin.
#[async_trait]
pub trait McpSession: Send + Sync {
    /// The tools the server listed when it started.
    fn tools(&self) -> &[ToolSpec];

    /// The address of the account the server acts for, when it is known: the
    /// user's own, for « envoie-moi un mail ». By default, none.
    fn account(&self) -> Option<&AccountAddress> {
        None
    }

    /// The lookup tool [`object`](Self::object) calls for `call`, when it
    /// needs an object name from the server. The permission gate checks
    /// whether the user set that tool to « Jamais » before calling
    /// [`object`](Self::object).
    fn object_tool(&self, _call: &ToolCall) -> Option<ObjectTool> {
        None
    }

    /// Why `call` cannot run, checked from its arguments alone; `None` when
    /// this session has nothing against it. No default: a session that
    /// forgot it would let through what a card cannot show.
    fn refusal(&self, call: &ToolCall) -> Option<CallRefusal>;

    /// What the card of `call` says in `lang`, `object` the name
    /// [`object`](Self::object) read; `None` when the card keeps the gate's
    /// words. The gate asks it of a connection's session only: it trusts the
    /// text, which must come from the arguments and `object`.
    fn card(&self, call: &ToolCall, object: Option<&str>, lang: Lang) -> Option<CallCard>;

    /// What a plugin that declared `prepareCards` prepares for `call`
    /// without running it: its refusal, its card and its lookup tool; `None`
    /// for a session that prepares nothing. The gate bounds the wait and
    /// refuses the call when the answer is missing or unreadable.
    async fn prepare(
        &self,
        _call: &ToolCall,
        _object: Option<&str>,
        _lang: Lang,
        _cancel: CancellationToken,
    ) -> Option<Prepared> {
        None
    }

    /// The name of the object `call` acts on, read from the server before
    /// the permission gate shows its card.
    ///
    /// Cancel safe: when `cancel` fires, the lookup stops and returns
    /// [`CallObject::Unknown`].
    async fn object(
        &self,
        _turn_id: &TurnId,
        _call: &ToolCall,
        _cancel: CancellationToken,
    ) -> CallObject {
        CallObject::Unneeded
    }

    /// The source of a line under the clock that this session reads without
    /// the model when its connector declared one (ADR-0210). The core checks
    /// the user's permission on [`HomeLineSource::request`] through the gate
    /// before reading [`HomeLineSource::line`]. By default, none.
    fn home_line_source(&self) -> Option<&dyn HomeLineSource> {
        None
    }

    /// Calls `call.tool` with `call.arguments`, the turn's id in
    /// `_meta["jarvis/turnId"]` ([`crate::MCP_META_TURN_ID`], ENF-10) and its
    /// language in `_meta["jarvis/lang"]` ([`crate::MCP_META_LANG`], ADR-0169).
    ///
    /// When `cancel` fires, the server is told (`notifications/cancelled`)
    /// and the call returns at once, with an error result. A server that
    /// stops during the call, or had stopped, gives an error result too: a
    /// call always gets an answer the model can read.
    async fn call(
        &self,
        turn_id: &TurnId,
        lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult;

    /// [`call`](Self::call), with what the user said in
    /// `_meta["jarvis/said"]` ([`crate::MCP_META_SAID`], ADR-0182). A session
    /// with no such field sends the call without it.
    async fn call_with_said(
        &self,
        turn_id: &TurnId,
        lang: Lang,
        _said: &[SaidTurn],
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> SaidResult {
        self.call(turn_id, lang, call, cancel).await.into()
    }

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

/// A server reached outside the plugin host, handed to the engine whole: a
/// connection's (ADR-0102), whose tools the engine runs and the gate reviews
/// like a plugin's.
pub struct AttachedServer {
    /// The plugin id that owns its tools (`ConnectionId::owner`).
    pub owner: PluginId,
    /// The session, its tools listed.
    pub session: Box<dyn McpSession>,
    /// The permission metadata of each of its tools.
    pub tools: Vec<ToolPolicy>,
}

impl fmt::Debug for AttachedServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AttachedServer")
            .field("owner", &self.owner)
            .field("tools", &self.tools.len())
            .finish_non_exhaustive()
    }
}

/// Takes servers reached outside the plugin host into the engine: the
/// core's agent loop implements it, the connections' host drives it.
#[async_trait]
pub trait ServerHost: Send + Sync {
    /// Adds `server`'s tools under its owner, with their permission
    /// metadata; replaces a previous server of the same owner.
    ///
    /// # Errors
    ///
    /// [`EngineError::Mcp`] when one of its tools has the name of a tool
    /// already offered: the server is then stopped and nothing is added.
    async fn attach(&self, server: AttachedServer) -> Result<(), EngineError>;

    /// Stops `owner`'s server and removes its tools; nothing when there is
    /// none.
    async fn detach(&self, owner: &PluginId);

    /// Waits until `owner`'s server stops on its own (the connection closed)
    /// and says how; `None` once it is detached, or when there is none.
    async fn stopped(&self, owner: &PluginId) -> Option<ProcessExit>;
}
