//! One running MCP server: its tools, its calls, and the task that watches
//! its process, or its connection for a server online.

use async_trait::async_trait;
use jarvis_process::Child;
use jarvis_protocol::{
    AccountAddress, CallCard, CallObject, CallRefusal, HomeLine, HomeLineRequest, HomeLineSource,
    HomeRead, Lang, McpSession, ObjectTool, PLUGIN_PREPARE_TOOL, PluginId, PluginTokens, Prepared,
    ProcessExit, SaidResult, SaidTurn, Timestamp, ToolCall, ToolResult, ToolSpec, TurnId,
};
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult};
use rmcp::service::{RoleClient, RunningService, ServiceError};
use rmcp::{ClientHandler, Peer};
use tokio::sync::watch;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::object_lookup::{ObjectCards, ObjectLookup};
use crate::offered::Offered;
use crate::{convert, describe, prepared};

/// How long a plugin has to exit on its own once its connection closed,
/// before it is killed: the MCP specification asks a client to close the
/// server's input, wait for it to exit, and only then end it, and the
/// official Python SDK waits 2 s (`PROCESS_TERMINATION_TIMEOUT`). A plugin
/// that exits at once waits nothing: it is a ceiling (`docs/rules/numbers.md`).
pub const PLUGIN_EXIT_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// What the model reads when a server asked for something only the user can
/// answer and no card answered it.
const NOT_CONFIRMED: &str = "Nothing was done: the service wants the user's confirmation for this \
    action, and the user was not asked. Tell the user to set this tool to « Demander » in \
    Fonctions, then ask again.";

/// Why a call is refused when the plugin's prepared answer is missing.
const UNPREPARED: &str = "the plugin did not prepare this action's card, so it was refused";

/// How a registered server builds its line under the clock without the model
/// (ADR-0210).
#[derive(Clone, Copy)]
pub struct HomeLineReader {
    pub(crate) request: fn() -> HomeLineRequest,
    /// The error says why an answer cannot be read, without its content.
    pub(crate) extract: fn(&CallToolResult, Timestamp) -> Result<Option<HomeLine>, &'static str>,
}

impl std::fmt::Debug for HomeLineReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HomeLineReader")
            .field("tool", &(self.request)().tool)
            .finish_non_exhaustive()
    }
}

/// A plugin's MCP server, or a connection's, reached through `rmcp`.
pub(crate) struct RmcpSession {
    plugin_id: PluginId,
    server: String,
    tools: Vec<ToolSpec>,
    /// The arguments the model was not given.
    offered: Offered,
    /// How to read an object's name from the server before showing a card.
    object_lookup: Option<ObjectLookup>,
    /// How to word and refuse the server's changes on their cards.
    cards: Option<ObjectCards>,
    /// How to build the server's line under the clock without the model.
    home_line: Option<HomeLineReader>,
    /// The address of the account the server acts for, when known.
    account: Option<AccountAddress>,
    /// Where a plugin server gets its linked accounts' short tokens.
    accounts: Option<PluginTokens>,
    /// The plugin's servers prepare the cards and refusals of their calls.
    prepare_cards: bool,
    /// The tool the core reads the plugin's line under the clock from.
    home_read: Option<HomeRead>,
    /// Sends the requests; usable from several calls at once.
    peer: Peer<RoleClient>,
    /// Set once by the watching task, when the server stopped.
    exit: watch::Receiver<Option<ProcessExit>>,
    /// Asks the watching task to stop the server.
    stop: CancellationToken,
    /// Cancels `stop` when the session is dropped: no server outlives its
    /// session.
    _stop_on_drop: DropGuard,
}

impl RmcpSession {
    /// Watches `child`, a plugin's process, or the connection alone for a
    /// server online (`None`), serving `service`, until it stops or `stop`
    /// fires.
    pub(crate) fn run<H: ClientHandler>(
        plugin_id: PluginId,
        server: String,
        tools: Vec<ToolSpec>,
        child: Option<Child>,
        service: RunningService<RoleClient, H>,
        stop: CancellationToken,
    ) -> Self {
        let (exit_sender, exit) = watch::channel(None);
        let peer = service.peer().clone();
        tokio::spawn(watch_server(
            // Copies: the watcher takes its own, the session keeps these.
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
            offered: Offered::default(),
            object_lookup: None,
            cards: None,
            home_line: None,
            account: None,
            accounts: None,
            prepare_cards: false,
            home_read: None,
            peer,
            exit,
            _stop_on_drop: stop.clone().drop_guard(),
            stop,
        }
    }

    /// Refuses a call that uses an argument `offered` keeps from the model.
    pub(crate) fn with_offered(mut self, offered: Offered) -> Self {
        self.offered = offered;
        self
    }

    /// Reads the name of an object before the permission card shows.
    pub(crate) fn with_object_lookup(mut self, lookup: Option<ObjectLookup>) -> Self {
        self.object_lookup = lookup;
        self
    }

    /// Words the cards of the server's changes.
    pub(crate) fn with_cards(mut self, cards: Option<ObjectCards>) -> Self {
        self.cards = cards;
        self
    }

    /// Builds the line under the clock without the model when the gate allows it.
    pub(crate) fn with_home_line(mut self, reader: Option<HomeLineReader>) -> Self {
        self.home_line = reader;
        self
    }

    /// Says whose account the server acts for.
    pub(crate) fn with_account(mut self, account: Option<AccountAddress>) -> Self {
        self.account = account;
        self
    }

    /// Gives a plugin server the short tokens of its linked accounts at
    /// each call (`_meta["jarvis/accounts"]`).
    pub(crate) fn with_accounts(mut self, accounts: Option<PluginTokens>) -> Self {
        self.accounts = accounts;
        self
    }

    /// The servers prepare the cards and refusals of their calls.
    pub(crate) fn with_prepare_cards(mut self, prepare_cards: bool) -> Self {
        self.prepare_cards = prepare_cards;
        self
    }

    /// The tool the core reads the plugin's line under the clock from.
    pub(crate) fn with_home_read(mut self, home_read: Option<HomeRead>) -> Self {
        self.home_read = home_read;
        self
    }

    /// Calls `tool` with `arguments` and the plugin's short account tokens
    /// in `_meta`, when `tokens`; `Err(())` when the server fails or asks
    /// something only the user can answer.
    async fn hidden_call(
        &self,
        tool: &'static str,
        arguments: serde_json::Map<String, serde_json::Value>,
        tokens: bool,
        cancel: CancellationToken,
    ) -> Result<CallToolResult, ()> {
        let mut params = CallToolRequestParams::new(tool);
        params.arguments = Some(arguments);
        if tokens {
            let lent = match &self.accounts {
                Some(accounts) => tokio::select! {
                    biased;
                    () = cancel.cancelled() => return Err(()),
                    lent = accounts.tokens(&self.plugin_id) => lent,
                },
                None => Vec::new(),
            };
            convert::add_accounts(&mut params, &lent);
        }
        let response = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(()),
            response = self.peer.call_tool_once(params) => response,
        };
        match response {
            Ok(CallToolResponse::Complete(result)) if !result.is_error.unwrap_or(false) => {
                Ok(result)
            }
            _ => Err(()),
        }
    }

    /// The prepared answer of the plugin's server for `call`.
    async fn prepared_card(
        &self,
        call: &ToolCall,
        object: Option<&str>,
        lang: Lang,
        cancel: CancellationToken,
    ) -> Prepared {
        let mut arguments = serde_json::Map::new();
        arguments.insert("phase".to_owned(), serde_json::json!("card"));
        arguments.insert(
            "tool".to_owned(),
            serde_json::Value::String(call.tool.clone()),
        );
        arguments.insert("arguments".to_owned(), call.arguments.clone());
        arguments.insert("lang".to_owned(), serde_json::json!(lang.code()));
        if let Some(object) = object {
            arguments.insert("object".to_owned(), serde_json::json!(object));
        }
        let done = match self
            .hidden_call(PLUGIN_PREPARE_TOOL, arguments, false, cancel)
            .await
        {
            Ok(result) => result.structured_content.and_then(prepared::card),
            Err(()) => None,
        };
        done.unwrap_or_else(|| Prepared {
            refusal: Some(CallRefusal::Always(UNPREPARED.to_owned())),
            card: None,
            lookup: None,
        })
    }

    /// Reads the name of the object a plugin's call acts on through the
    /// plugin's own lookup.
    async fn prepared_object(&self, call: &ToolCall, cancel: CancellationToken) -> CallObject {
        let mut arguments = serde_json::Map::new();
        arguments.insert("phase".to_owned(), serde_json::json!("object"));
        arguments.insert(
            "tool".to_owned(),
            serde_json::Value::String(call.tool.clone()),
        );
        arguments.insert("arguments".to_owned(), call.arguments.clone());
        let found = match self
            .hidden_call(PLUGIN_PREPARE_TOOL, arguments, true, cancel)
            .await
        {
            Ok(result) => result.structured_content.and_then(prepared::object_name),
            Err(()) => None,
        };
        if found.is_none() {
            tracing::warn!(
                plugin_id = %self.plugin_id,
                server = %self.server,
                tool = %call.tool,
                "could not read the object name before the card"
            );
        }
        found.map_or(CallObject::Unknown, CallObject::Named)
    }

    /// Reads the plugin's line under the clock through its declared tool.
    async fn prepared_home(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<HomeLine> {
        let read = self.home_read.as_ref()?;
        if call.tool != read.tool
            || !self.tools.iter().any(|spec| spec.name == call.tool)
            || cancel.is_cancelled()
        {
            return None;
        }
        let mut arguments = serde_json::Map::new();
        arguments.insert("phase".to_owned(), serde_json::json!("home"));
        arguments.insert(
            "tool".to_owned(),
            serde_json::Value::String(call.tool.clone()),
        );
        arguments.insert("arguments".to_owned(), call.arguments.clone());
        arguments.insert("now".to_owned(), serde_json::json!(now.get()));
        let answer = match self
            .hidden_call(PLUGIN_PREPARE_TOOL, arguments, true, cancel)
            .await
        {
            Ok(result) => result
                .structured_content
                .map_or(Err("the answer is empty"), prepared::home_line),
            Err(()) => Err("the plugin did not answer"),
        };
        match answer {
            Ok(line) => line,
            Err(failure) => {
                tracing::warn!(
                    plugin_id = %self.plugin_id,
                    server = %self.server,
                    tool = %call.tool,
                    failure,
                    "could not read the home line"
                );
                None
            }
        }
    }

    /// Runs `call`: a form the server asks is never answered here; a plugin
    /// answers a service's form itself when the core marked the call asked.
    async fn run_call(&self, params: CallToolRequestParams) -> Result<CallToolResult, CallFailure> {
        match self.peer.call_tool_once(params).await? {
            CallToolResponse::Complete(result) => Ok(result),
            CallToolResponse::InputRequired(_) => Err(CallFailure::NotConfirmed),
            _ => Err(ServiceError::UnexpectedResponse.into()),
        }
    }
}

/// Why a call gave no result.
enum CallFailure {
    /// The server wants an approval the user did not give.
    NotConfirmed,
    /// The request failed.
    Service(ServiceError),
}

impl From<ServiceError> for CallFailure {
    fn from(err: ServiceError) -> Self {
        Self::Service(err)
    }
}

/// Waits until the process exits, the connection closes, or `stop` fires
/// (which closes the connection), then makes sure the process is gone and
/// publishes how it ended. A stop Jarvis asked for is told apart by the
/// caller, which asked: this side only keeps it out of the warnings.
async fn watch_server<H: ClientHandler>(
    plugin_id: PluginId,
    server: String,
    child: Option<Child>,
    service: RunningService<RoleClient, H>,
    stop: CancellationToken,
    exit: watch::Sender<Option<ProcessExit>>,
) {
    let ended = if let Some(child) = child {
        watch_process(&plugin_id, &server, child, service, &stop).await
    } else {
        let quit = service.waiting().await;
        if !stop.is_cancelled() {
            tracing::warn!(plugin_id = %plugin_id, server = %server, reason = ?quit, "MCP server online closed the connection");
        }
        ProcessExit {
            status: "the connection closed".to_owned(),
            last_error_line: None,
        }
    };
    // Closes the connection if the process died first.
    stop.cancel();
    exit.send_replace(Some(ended));
}

/// Waits until a plugin's process exits or its connection closes. In the
/// second case the plugin gets [`PLUGIN_EXIT_GRACE`] to finish on its own
/// (save what it holds, write its last line), and is killed only after.
async fn watch_process<H: ClientHandler>(
    plugin_id: &PluginId,
    server: &str,
    mut child: Child,
    service: RunningService<RoleClient, H>,
    stop: &CancellationToken,
) -> ProcessExit {
    let (ended, closed_first) = tokio::select! {
        ended = child.wait() => (ended, false),
        quit = service.waiting() => {
            if !stop.is_cancelled() {
                tracing::warn!(plugin_id = %plugin_id, server = %server, reason = ?quit, "plugin server closed the connection");
            }
            // `Child::wait` is cancel safe: the timeout may drop it.
            let ended = match tokio::time::timeout(PLUGIN_EXIT_GRACE, child.wait()).await {
                Ok(ended) => ended,
                Err(_still_running) => {
                    if let Err(err) = child.kill().await {
                        tracing::warn!(plugin_id = %plugin_id, server = %server, error = %err, "could not kill the plugin server");
                    }
                    child.wait().await
                }
            };
            (ended, true)
        }
    };
    let status = if closed_first {
        format!("closed the connection, then {}", ended.status)
    } else {
        if !stop.is_cancelled() {
            tracing::warn!(plugin_id = %plugin_id, server = %server, status = %ended.status, "plugin server exited");
        }
        ended.status
    };
    ProcessExit {
        status,
        last_error_line: ended.last_error_line,
    }
}

#[async_trait]
impl McpSession for RmcpSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    fn account(&self) -> Option<&AccountAddress> {
        self.account.as_ref()
    }

    fn object_tool(&self, call: &ToolCall) -> Option<ObjectTool> {
        let lookup = self.object_lookup?;
        let name = lookup.lookup_tool_for(&call.tool)?;
        Some(ObjectTool {
            name: name.to_owned(),
            kind: lookup.kind,
        })
    }

    fn refusal(&self, call: &ToolCall) -> Option<CallRefusal> {
        (self.cards?.refusal)(call)
    }

    fn card(&self, call: &ToolCall, object: Option<&str>, lang: Lang) -> Option<CallCard> {
        (self.cards?.card)(call, object, lang)
    }

    async fn prepare(
        &self,
        call: &ToolCall,
        object: Option<&str>,
        lang: Lang,
        cancel: CancellationToken,
    ) -> Option<Prepared> {
        if !self.prepare_cards {
            return None;
        }
        Some(self.prepared_card(call, object, lang, cancel).await)
    }

    async fn object(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> CallObject {
        let Some(lookup) = self.object_lookup else {
            if self.prepare_cards {
                return self.prepared_object(call, cancel).await;
            }
            return CallObject::Unneeded;
        };
        if lookup.lookup_tool_for(&call.tool).is_none() {
            return CallObject::Unneeded;
        }
        if cancel.is_cancelled() {
            return CallObject::Unknown;
        }
        let Some(params) = lookup.request(turn_id, call) else {
            return CallObject::Unknown;
        };
        let result = tokio::select! {
            biased;
            () = cancel.cancelled() => return CallObject::Unknown,
            response = self.peer.call_tool_once(params) => response,
        };
        match result {
            Ok(CallToolResponse::Complete(done)) => lookup
                .extract_name(&done)
                .map_or(CallObject::Unknown, CallObject::Named),
            Ok(_) => CallObject::Unknown,
            Err(err) => {
                let failure = describe::request(&err);
                tracing::warn!(
                    plugin_id = %self.plugin_id,
                    server = %self.server,
                    tool = %call.tool,
                    failure,
                    "could not read the object name before the card"
                );
                CallObject::Unknown
            }
        }
    }

    fn home_line_source(&self) -> Option<&dyn HomeLineSource> {
        if self.home_line.is_some() || self.home_read.is_some() {
            Some(self as &dyn HomeLineSource)
        } else {
            None
        }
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
        if self.offered.is_target(&call.tool) {
            let reason = format!("Nothing was done: `{}` is not offered here.", call.tool);
            return convert::error_result(&call.id, reason).into();
        }
        let mut params = match self.offered.translate(&call.tool, &call.arguments) {
            Some(Ok(translated)) => {
                convert::translated_params(turn_id, lang, translated.tool, translated.arguments)
            }
            Some(Err(reason)) => return convert::error_result(&call.id, reason).into(),
            None => {
                let params = match convert::call_params(turn_id, lang, call) {
                    Ok(params) => params,
                    Err(reason) => return convert::error_result(&call.id, reason).into(),
                };
                if let Some(unshown) = self.offered.unshown(&call.tool, &call.arguments) {
                    let reason = format!(
                        "Nothing was done: `{unshown}` is not an argument of this tool here. Call \
                         it again with its other arguments."
                    );
                    return convert::error_result(&call.id, reason).into();
                }
                params
            }
        };
        convert::add_said(&mut params, said);
        let tokens = match &self.accounts {
            Some(accounts) => tokio::select! {
                biased;
                () = cancel.cancelled() => {
                    return convert::error_result(&call.id, "the call was cancelled").into();
                }
                tokens = accounts.tokens(&self.plugin_id) => tokens,
            },
            None => Vec::new(),
        };
        convert::add_accounts(&mut params, &tokens);
        tokio::select! {
            // Dropping the request tells the server (`notifications/cancelled`).
            () = cancel.cancelled() => convert::error_result(&call.id, "the call was cancelled").into(),
            result = self.run_call(params) => match result {
                Ok(result) => convert::said_result(&call.id, result),
                Err(CallFailure::NotConfirmed) => {
                    tracing::warn!(plugin_id = %self.plugin_id, tool = %call.tool, "the server wants an approval the user did not give");
                    convert::error_result(&call.id, NOT_CONFIRMED).into()
                }
                Err(CallFailure::Service(err)) => {
                    // The log names the failure; the model, which reads the
                    // plugin's output anyway, gets its words.
                    let failure = describe::request(&err);
                    tracing::warn!(plugin_id = %self.plugin_id, server = %self.server, tool = %call.tool, failure, "plugin tool call failed");
                    convert::error_result(&call.id, describe::for_the_model(&err)).into()
                }
            },
        }
    }

    async fn stopped(&self) -> ProcessExit {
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

#[async_trait]
impl HomeLineSource for RmcpSession {
    fn request(&self) -> Option<HomeLineRequest> {
        if let Some(reader) = self.home_line {
            let request = (reader.request)();
            return self
                .tools
                .iter()
                .any(|spec| spec.name == request.tool)
                .then_some(request);
        }
        let read = self.home_read.as_ref()?;
        let request = HomeLineRequest {
            tool: read.tool.clone(),
            arguments: serde_json::Value::Object(
                read.arguments
                    .iter()
                    .map(|(name, value)| (name.clone(), serde_json::Value::String(value.clone())))
                    .collect(),
            ),
        };
        self.tools
            .iter()
            .any(|spec| spec.name == request.tool)
            .then_some(request)
    }

    async fn line(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<HomeLine> {
        let Some(reader) = self.home_line else {
            return self.prepared_home(call, now, cancel).await;
        };
        let expected = (reader.request)();
        if call.tool != expected.tool
            || !self.tools.iter().any(|spec| spec.name == call.tool)
            || cancel.is_cancelled()
        {
            return None;
        }
        // Copies: the trait lends the call, the request owns its parameters.
        let arguments = match &call.arguments {
            serde_json::Value::Object(map) => Some(map.clone()),
            serde_json::Value::Null => None,
            _other => return None,
        };
        let mut params = CallToolRequestParams::new(call.tool.clone());
        params.arguments = arguments;
        let result = tokio::select! {
            biased;
            () = cancel.cancelled() => return None,
            response = self.peer.call_tool_once(params) => response,
        };
        let failure = match result {
            Ok(CallToolResponse::Complete(done)) => match (reader.extract)(&done, now) {
                Ok(line) => return line,
                Err(reason) => reason.to_owned(),
            },
            // An approval prompt (`InputRequired`) or any other response is
            // never answered without the user.
            Ok(_) => "the server asked for something only the user can answer".to_owned(),
            Err(err) => describe::request(&err),
        };
        tracing::warn!(
            plugin_id = %self.plugin_id,
            server = %self.server,
            tool = %call.tool,
            failure,
            "could not read the home line"
        );
        None
    }
}

/// How a server whose watching task vanished stopped, as far as anyone can
/// tell.
fn lost() -> ProcessExit {
    ProcessExit {
        status: "the plugin server's watcher ended".to_owned(),
        last_error_line: None,
    }
}
