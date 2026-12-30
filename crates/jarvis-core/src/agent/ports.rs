//! What the agent loop needs from the core's other parts: the tools
//! (implemented by the plugin host) and the permission gate.
//! The model comes through `jarvis_protocol::ChatModel`, shared with the
//! model crate. Each is a trait, so the loop is tested with doubles and the
//! real parts plug in without changing it.

use std::collections::HashMap;

use async_trait::async_trait;
use jarvis_protocol::card::CardField;
use jarvis_protocol::{
    ConnectionCard, EngineError, Lang, MailUse, McpSession, PluginEngineSpec, PluginId,
    PluginNoticeMessage, ProcessExit, SaidResult, SaidTurn, ToolCall, ToolCallId, ToolOutcome,
    ToolPolicy, ToolResult, ToolSpec, TurnId,
};
use serde_json::Value;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

/// A tool a plugin offers, with the plugin it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredTool {
    /// The plugin.
    pub plugin_id: PluginId,
    /// The tool, as its MCP server lists it.
    pub spec: ToolSpec,
}

/// Runs the plugins' tools (MCP servers through `rmcp`).
#[async_trait]
pub trait ToolExecutor: Send + Sync {
    /// The tools of the enabled plugins.
    async fn tools(&self) -> Vec<RegisteredTool>;

    /// Runs one call, allowed by the gate, with the turn's language, and
    /// returns its result. When `cancel` fires the executor stops the call
    /// (MCP `notifications/cancelled`). The loop also stops waiting after 30 s.
    async fn call(
        &self,
        turn_id: &TurnId,
        lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult;

    /// [`call`](Self::call), with what the user said, for a tool whose
    /// manifest declares `hearsRequest` (ADR-0182, ADR-0191).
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

    /// Starts a plugin's MCP servers and adds its tools (plugin enabled).
    ///
    /// # Errors
    ///
    /// [`EngineError::Mcp`] when a server cannot start or lists its tools
    /// wrongly.
    async fn register(&self, plugin: &PluginEngineSpec) -> Result<(), EngineError>;

    /// Adds the tools of one server already running, owned by `owner`: a
    /// connection's server online (ADR-0102). [`unregister`](Self::unregister)
    /// removes them. An executor that runs no such server stops it and
    /// refuses it.
    ///
    /// # Errors
    ///
    /// [`EngineError::Mcp`] when the server lists a tool twice or one that
    /// another owner has.
    async fn attach(
        &self,
        owner: &PluginId,
        session: Box<dyn McpSession>,
    ) -> Result<(), EngineError> {
        session.stop().await;
        Err(EngineError::Mcp {
            plugin_id: owner.clone(),
            name: owner.to_string(),
            reason: "this executor runs no server online".to_owned(),
        })
    }

    /// Waits until a server of `owner` stops on its own, and says how;
    /// `None` once it is removed, or when it is not there.
    async fn stopped(&self, _owner: &PluginId) -> Option<ProcessExit> {
        None
    }

    /// Stops a plugin's servers and removes its tools (plugin disabled).
    async fn unregister(&self, plugin_id: &PluginId);

    /// The plugins' notices, single consumer (see `Engine::take_notices`).
    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>>;
}

/// What the gate decided for one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Run it, with the arguments in [`Reviewed::call`].
    Allow,
    /// Do not run it: the user said « non ». Their choice, not a failure.
    UserRefused,
    /// Do not run it; the reason goes back to the model.
    Refuse {
        /// Why: a protected folder, a call it could not check…
        reason: String,
    },
}

/// A call after the gate's review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reviewed {
    /// The call, with its canonical arguments and summary: what is validated
    /// is what runs (ADR-0007).
    pub call: ToolCall,
    /// The decision.
    pub verdict: Verdict,
}

/// What the loop knows about a plan besides its calls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanFacts<'a> {
    /// The turn's language: the plan is worded in it.
    pub lang: Lang,
    /// The tools whose results, text from outside, the model read earlier in
    /// this turn: the plan carries them, so the card warns that the step may
    /// come from that text (ADR-0030).
    pub untrusted_sources: &'a [String],
    /// For each `settings.set` of the plan, the value in use of its setting,
    /// which the card shows next to the new one.
    pub settings_now: &'a HashMap<ToolCallId, Value>,
    /// For each `plugins.enable` of the plan that names a plugin the user
    /// left off, that plugin's name: the card asks to turn it on.
    pub plugins_off: &'a HashMap<ToolCallId, String>,
    /// For each call that names an object by its id alone, the object's name
    /// in the listing that gave the id: the card says which one it acts on.
    pub named: &'a HashMap<ToolCallId, String>,
    /// The calls that modify an object by an identifier read only in an
    /// earlier request: the gate asks a confirmation card naming the object
    /// with no « always », whatever the tool's permission (ADR-0184).
    pub earlier_ids: &'a [ToolCallId],
    /// The servers a search of this turn found, with the service searched:
    /// the card of a `connections.add` takes its fields from these, never
    /// from the model's arguments (ADR-0178).
    pub found: &'a [ConnectionCard],
}

/// The permission gate (ADR-0007, ADR-0010).
#[async_trait]
pub trait PlanGate: Send + Sync {
    /// Reviews the tool calls of one model answer together, as one plan:
    /// announces it (`tool.plan`), asks for validation when a tool's
    /// permission wants it (`permission.request`) and waits for the answer. Returns one
    /// [`Reviewed`] per call; the loop matches them by call id and refuses a
    /// call left out. Every tool call goes through here: none runs without it
    /// (spec §6.2). `facts` says what the plan shows besides the calls.
    async fn review(
        &self,
        turn_id: &TurnId,
        calls: Vec<ToolCall>,
        facts: &PlanFacts<'_>,
        cancel: &CancellationToken,
    ) -> Vec<Reviewed>;

    /// The call as it runs when `call` may run unseen, outside any turn: a
    /// plugin's tool that only reads, its paths judged as for any call, that
    /// its permission and the user's rules neither announce nor ask.
    /// `None` for any other call, which goes through
    /// [`review`](Self::review) in a turn. By default, none runs unseen.
    async fn unseen(&self, _call: ToolCall, _lang: Lang) -> Option<ToolCall> {
        None
    }

    /// The call as it runs when `call` may run unasked, outside any turn:
    /// only when a whole-tool `allow` rule (« Toujours ») covers the tool
    /// and the gate assesses it as `Planned` without validation (ADR-0084,
    /// ADR-0151). An argument-only rule, « Demander », « Jamais », a missing
    /// or unknown policy, or anything that asks every time returns `None`
    /// without opening a card. By default, none runs unasked.
    async fn unasked(&self, _call: ToolCall) -> Option<ToolCall> {
        None
    }

    /// Signals whenever the gate's rules or tool policies change, so a
    /// background reader can drop an item as soon as its right is withdrawn
    /// or read it as soon as « Toujours » is granted. `None` for a double
    /// whose rights never change.
    fn changes(&self) -> Option<watch::Receiver<u64>> {
        None
    }

    /// Whether `call`'s result is text from outside (its manifest's
    /// `untrustedOutput`, ADR-0030). By default, no.
    fn untrusted_output(&self, _call: &ToolCall) -> bool {
        false
    }

    /// Whether `call` is of a plugin's tool that changes nothing (its
    /// manifest's `access`): an answer that says it cancelled or wrote
    /// something is not backed by it. By default, no.
    fn changes_nothing(&self, _call: &ToolCall) -> bool {
        false
    }

    /// The arguments of `call` that name an object by an identifier a tool
    /// gave, as JSON pointers (its manifest's `ids`, ADR-0112): the loop
    /// runs the model's call only when each value appeared in a tool result
    /// of the turn. By default, none.
    fn ids(&self, _call: &ToolCall) -> Vec<String> {
        Vec::new()
    }

    /// Whether `call` only looks something up: a plugin's tool that changes
    /// nothing, or a lookup Jarvis knows of an online account. By default, no.
    fn looks_up(&self, _call: &ToolCall) -> bool {
        false
    }

    /// What `tool` of `plugin` does for the user's mails (its manifest's
    /// `mail`), kept after the plugin is turned off. By default, nothing.
    fn mail(&self, _plugin: &PluginId, _tool: &str) -> Option<MailUse> {
        None
    }

    /// The fields of `call`'s approval card (its manifest's `card` or its
    /// known service's). By default, none.
    fn card(&self, _call: &ToolCall) -> Vec<CardField> {
        Vec::new()
    }

    /// Whether `tool` of `plugin` receives what the user said and may mark a
    /// refused call unrun (its manifest's `hearsRequest`, ADR-0182, ADR-0191).
    /// By default, no.
    fn hears(&self, _plugin: &PluginId, _tool: &str) -> bool {
        false
    }

    /// Whether `tool` hears the user's request (`hearsRequest`) and changes
    /// something (`access = "changes"`): a past call to it marks that earlier
    /// request as handled (`SaidTurn::done`, ADR-0182, ADR-0191). By default,
    /// no.
    fn changes_heard(&self, _tool: &str) -> bool {
        false
    }

    /// The argument that takes the path of a file whose name ends with
    /// `extension` (lowercase, without its dot), when `tool` of `plugin` opens
    /// such a file (its manifest's `opens`, ADR-0126). By default, none.
    fn opens(&self, _plugin: &PluginId, _tool: &str, _extension: &str) -> Option<String> {
        None
    }

    /// The path of the file `call` reads, when its tool is one that opens the
    /// user's files (its manifest's `opens`, ADR-0126). By default, none.
    fn reads_file(&self, _call: &ToolCall) -> Option<String> {
        None
    }

    /// The sentence that says the wait of `call`, in `lang`, when its tool
    /// is slow (its manifest's `slow`, ADR-0108). By default, none.
    fn slow(&self, _call: &ToolCall, _lang: Lang) -> Option<String> {
        None
    }

    /// What the user is told of `call`, which ended as `outcome`, in `lang`
    /// (ADR-0132): what was done, else the step that was not; `name` is the
    /// object it names by its id ([`PlanFacts::named`]). `None` for a call
    /// that changes nothing. By default, none.
    fn receipt(
        &self,
        _call: &ToolCall,
        _outcome: ToolOutcome,
        _name: Option<&str>,
        _lang: Lang,
    ) -> Option<String> {
        None
    }

    /// Whether the user set `tool` to « Jamais » (ADR-0084): every call of it
    /// is refused, so the loop leaves it out of the request. By default, no.
    fn never(&self, _tool: &str) -> bool {
        false
    }

    /// Learns the permission metadata of a plugin's tools (its manifest's
    /// `tools`), when the plugin is enabled. It takes them: the gate keeps
    /// them parsed, moved rather than copied.
    fn register(&self, _plugin_id: &PluginId, _tools: Vec<ToolPolicy>) {}

    /// Forgets them, when the plugin is disabled.
    fn unregister(&self, _plugin_id: &PluginId) {}
}
