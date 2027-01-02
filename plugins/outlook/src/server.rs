//! The MCP face of the plugin: its tools, and the Graph calls they make with
//! the short token of the account the core lent in `_meta`.

use std::future::Future;
use std::sync::Arc;

use jarvis_protocol::{MCP_META_NAMES, ToolSpec};
use jiff::tz::TimeZone;
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use serde_json::{Map, Value};
use tokio_util::sync::CancellationToken;

use crate::accounts;
use crate::aliases::Aliases;
use crate::calendar::{self, Done};
use crate::graph::{Http, Url};
use crate::names::OutlookTool;
use crate::tools;

/// The address Microsoft Graph answers at.
pub(crate) const GRAPH: &str = "https://graph.microsoft.com/v1.0/";

/// Where the plugin sends its requests, which its tests move to this machine.
#[derive(Debug, Clone)]
pub struct Config {
    /// Graph's base address, ending with a slash.
    pub graph: String,
    /// Refuses any address that is not `https`.
    pub https_only: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            graph: GRAPH.to_owned(),
            https_only: true,
        }
    }
}

struct Inner {
    base: Url,
    http: Http,
    mail: Aliases,
    calendar: Aliases,
}

/// The Outlook plugin's MCP server.
#[derive(Clone)]
pub struct OutlookServer {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for OutlookServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutlookServer").finish_non_exhaustive()
    }
}

impl OutlookServer {
    /// The server against `config`'s Graph address.
    ///
    /// # Errors
    ///
    /// Why the address cannot be read or the HTTP client cannot be built.
    pub fn new(config: &Config) -> Result<Self, String> {
        let base = Url::parse(&config.graph)
            .map_err(|err| format!("Graph's address cannot be read: {err}"))?;
        let http = Http::new(config.https_only)?;
        Ok(Self {
            inner: Arc::new(Inner {
                base,
                http,
                mail: Aliases::new('m'),
                calendar: Aliases::new('e'),
            }),
        })
    }

    /// Runs `tool` with `arguments` and the short token of its account.
    /// `Err` is the reason the model reads.
    pub(crate) async fn dispatch(
        &self,
        tool: OutlookTool,
        arguments: &Value,
        token: Option<String>,
        cancel: CancellationToken,
    ) -> Result<Done, String> {
        if cancel.is_cancelled() {
            return Err("The call was cancelled.".to_owned());
        }
        let Some(token) = token else {
            return Err(sign_in(tool));
        };
        let graph =
            crate::graph::Graph::new(self.inner.base.clone(), self.inner.http.clone(), token);
        let run = async {
            match tool {
                OutlookTool::SearchMessages
                | OutlookTool::GetMessage
                | OutlookTool::CreateDraft
                | OutlookTool::SendMessage => tools::run(&graph, &self.inner.mail, tool, arguments)
                    .await
                    .map(Done::from),
                OutlookTool::ListEvents
                | OutlookTool::GetEvent
                | OutlookTool::CreateEvent
                | OutlookTool::UpdateEvent => {
                    let zone = TimeZone::system();
                    calendar::run(&graph, &self.inner.calendar, &zone, tool, arguments).await
                }
            }
        };
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(cut(tool, "The call was cancelled.")),
            done = run => done,
        }
    }

    /// Handles a `tools/call` request: resolves the tool name, reads its
    /// account's short token from `meta`, dispatches the call and wraps its
    /// result.
    pub(crate) async fn handle_call(
        &self,
        request: CallToolRequestParams,
        meta: &MetaObject,
        cancel: CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tool) = OutlookTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name),
                None,
            ));
        };
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let answer = match accounts::token(meta, tool.accounts()) {
            Ok(token) => self.dispatch(tool, &arguments, token, cancel).await,
            Err(accounts::TwoLinked) => Err(TWO_LINKED.to_owned()),
        };
        Ok(match answer {
            Ok(done) => answered(done),
            Err(reason) => CallToolResult::error(vec![ContentBlock::text(reason)]).into(),
        })
    }

    /// All the tools, mailbox first, as the manifest lists them.
    pub(crate) fn all_tools() -> Vec<Tool> {
        tools::specs()
            .into_iter()
            .chain(calendar::specs())
            .map(to_tool)
            .collect()
    }
}

fn to_tool(spec: ToolSpec) -> Tool {
    let schema = match spec.input_schema {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    Tool::new(spec.name, spec.description, schema)
}

/// A successful result, with the names of the objects it lists in `_meta`
/// (ADR-0239).
fn answered(done: Done) -> CallToolResponse {
    let mut result = CallToolResult::success(vec![ContentBlock::text(done.text)]);
    if let Some(names) = done.names.filter(|names| !names.is_empty()) {
        let names = names
            .into_iter()
            .map(|(id, name)| (id, Value::String(name)))
            .collect();
        let mut meta = Map::with_capacity(1);
        meta.insert(MCP_META_NAMES.to_owned(), Value::Object(names));
        result.meta = Some(MetaObject(meta));
    }
    result.into()
}

/// What the model reads when a personal and a work account are both linked.
const TWO_LINKED: &str = "A personal and a work account are both linked, or could not be read: the user keeps one of them in Fonctions. Nothing was read, written or sent.";

/// What the model reads when the account is not linked.
fn sign_in(tool: OutlookTool) -> String {
    if tool.is_mailbox() {
        "Outlook asks for a new sign-in: the user reconnects it in Fonctions.".to_owned()
    } else {
        "Outlook Calendar asks for a new sign-in: the user reconnects it in Fonctions.".to_owned()
    }
}

/// What the model reads of a call cut short: a sending or a change may
/// already have happened.
fn cut(tool: OutlookTool, why: &str) -> String {
    match tool {
        OutlookTool::SendMessage => format!("{why} {}", tools::MAYBE_SENT),
        OutlookTool::CreateEvent | OutlookTool::UpdateEvent => {
            format!("{why} {}", calendar::MAYBE_CHANGED)
        }
        // A copy: the reason is lent, and these tools add no warning to it.
        _ => why.to_owned(),
    }
}

impl ServerHandler for OutlookServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(Self::all_tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.handle_call(request, &context.meta, context.ct.clone())
            .await
    }
}
