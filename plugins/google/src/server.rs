//! The MCP face of the plugin: lists Google's offered tools and calls them
//! with the short token of the account lent in `_meta`.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;

use jarvis_protocol::{
    CallRefusal, CardDetail, Decision, Lang, MCP_META_ASKED, ObjectKind, PLUGIN_PREPARE_TOOL,
    PluginId, Timestamp, ToolCall, ToolCallId, TurnId,
};
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio_util::sync::CancellationToken;

use crate::accounts;
use crate::agenda;
use crate::fetch;
use crate::mailbox;
use crate::servers::{self, SERVERS};

/// Where the plugin sends its requests, which its tests move to this machine.
#[derive(Debug, Clone)]
pub struct Config {
    /// The six Google MCP endpoints, by account id.
    pub endpoints: BTreeMap<String, String>,
    /// Refuses any address that is not `https`.
    pub https_only: bool,
}

impl Default for Config {
    fn default() -> Self {
        let endpoints = SERVERS
            .iter()
            .map(|server| {
                (
                    server.account.to_owned(),
                    format!("{}/mcp/v1", server.origin),
                )
            })
            .collect();
        Self {
            endpoints,
            https_only: true,
        }
    }
}

struct Inner {
    http: fetch::Http,
    endpoints: BTreeMap<String, String>,
    tools: tokio::sync::Mutex<Option<Vec<Tool>>>,
}

/// The Google plugin's MCP server.
#[derive(Clone)]
pub struct GoogleServer {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for GoogleServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleServer").finish_non_exhaustive()
    }
}

impl GoogleServer {
    /// The server against `config`'s endpoints.
    ///
    /// # Errors
    ///
    /// Why the HTTP client cannot be built.
    pub fn new(config: &Config) -> Result<Self, String> {
        let http = fetch::Http::new(config.https_only)?;
        Ok(Self {
            inner: Arc::new(Inner {
                http,
                // A copy: the server keeps its endpoints, the config is lent.
                endpoints: config.endpoints.clone(),
                tools: tokio::sync::Mutex::new(None),
            }),
        })
    }

    fn endpoint(&self, account: &str) -> Result<&str, String> {
        self.inner
            .endpoints
            .get(account)
            .map(String::as_str)
            .ok_or_else(|| format!("no endpoint for the account {account}"))
    }

    pub(crate) async fn all_tools(&self, cancel: &CancellationToken) -> Result<Vec<Tool>, String> {
        let mut guard = self.inner.tools.lock().await;
        if let Some(tools) = guard.as_ref() {
            return Ok(tools.clone());
        }
        let mut all = Vec::new();
        for server in &SERVERS {
            let endpoint = self.endpoint(server.account)?;
            let raw = fetch::list_tools(&self.inner.http, endpoint, cancel).await?;
            all.extend(server.offered.apply(raw));
        }
        *guard = Some(all.clone());
        Ok(all)
    }

    async fn prepare(
        &self,
        arguments: &Value,
        meta: &MetaObject,
        cancel: CancellationToken,
    ) -> Result<Value, String> {
        let args = PrepareArgs::deserialize(arguments)
            .map_err(|_unreadable| "bad prepare arguments".to_owned())?;
        match args.phase.as_str() {
            "card" => prepare_card(args),
            "object" => self.prepare_object(args, meta, cancel).await,
            "home" => self.prepare_home(args, meta, cancel).await,
            _ => Err("unknown prepare phase".to_owned()),
        }
    }

    async fn prepare_object(
        &self,
        args: PrepareArgs,
        meta: &MetaObject,
        cancel: CancellationToken,
    ) -> Result<Value, String> {
        let server =
            servers::service_of_tool(&args.tool).ok_or_else(|| "unknown tool".to_owned())?;
        let lookup =
            servers::lookup_for(&args.tool).ok_or_else(|| "no lookup for this tool".to_owned())?;
        let token = accounts::token(meta, server.account).ok_or_else(|| sign_in(server.account))?;
        let call = ToolCall {
            id: ToolCallId::new("lookup"),
            plugin_id: PluginId::new("jarvis.google"),
            tool: args.tool,
            arguments: args.arguments,
            decision: None,
            summary: None,
            label: None,
        };
        let request = lookup
            .request(&TurnId::new("prepare"), &call)
            .ok_or_else(|| "the object could not be named: its identifier is missing".to_owned())?;
        let sent = Value::Object(request.arguments.unwrap_or_default());
        let endpoint = self.endpoint(server.account)?;
        let result = fetch::call(
            &self.inner.http,
            endpoint,
            &token,
            lookup.lookup_tool,
            &sent,
            false,
            &cancel,
        )
        .await?;
        if result.is_error.unwrap_or(false) {
            return Err("the object could not be named".to_owned());
        }
        let name = lookup
            .extract_name(&result)
            .ok_or_else(|| "the object could not be named".to_owned())?;
        Ok(json!({ "name": name }))
    }

    async fn prepare_home(
        &self,
        args: PrepareArgs,
        meta: &MetaObject,
        cancel: CancellationToken,
    ) -> Result<Value, String> {
        let server =
            servers::service_of_tool(&args.tool).ok_or_else(|| "unknown tool".to_owned())?;
        let token = accounts::token(meta, server.account).ok_or_else(|| sign_in(server.account))?;
        let now = args.now.ok_or_else(|| "no clock given".to_owned())?;
        let expected = agenda::request();
        if args.tool != expected.tool {
            return Err("unknown agenda tool".to_owned());
        }
        let arguments = if args.arguments.is_null() {
            expected.arguments
        } else {
            args.arguments
        };
        let endpoint = self.endpoint(server.account)?;
        let result = fetch::call(
            &self.inner.http,
            endpoint,
            &token,
            &args.tool,
            &arguments,
            false,
            &cancel,
        )
        .await?;
        if result.is_error.unwrap_or(false) {
            return Err("the server answered an error".to_owned());
        }
        match agenda::extract(&result, Timestamp::new(now)) {
            Ok(Some(line)) => Ok(json!({ "line": line })),
            Ok(None) => Ok(json!({})),
            Err(reason) => Err(reason.to_owned()),
        }
    }

    /// Runs `tool` with `arguments` and the short token of its account.
    pub(crate) async fn handle_call(
        &self,
        request: CallToolRequestParams,
        meta: &MetaObject,
        cancel: CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        if request.name.as_ref() == PLUGIN_PREPARE_TOOL {
            return Ok(match self.prepare(&arguments, meta, cancel).await {
                Ok(value) => answered_structured(value),
                Err(reason) => answered_error(reason),
            });
        }
        let tool = request.name.as_ref();
        let Some(server) = servers::service_of_tool(tool) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {tool}"),
                None,
            ));
        };
        if server.offered.is_target(tool) || !server.is_offered(tool) {
            return Ok(answered_error(format!(
                "Nothing was done: `{tool}` is not offered here."
            )));
        }
        if let Some(unshown) = server.offered.unshown(tool, &arguments) {
            let reason = format!(
                "Nothing was done: `{unshown}` is not an argument of this tool here. Call it \
                 again with its other arguments."
            );
            return Ok(answered_error(reason));
        }
        let Some(token) = accounts::token(meta, server.account) else {
            return Ok(answered_error(sign_in(server.account)));
        };
        let (target, sent) = match server.offered.translate(tool, &arguments) {
            Some(Ok(call)) => (call.tool.to_owned(), Value::Object(call.arguments)),
            Some(Err(reason)) => return Ok(answered_error(reason)),
            None => (tool.to_owned(), arguments),
        };
        let endpoint = match self.endpoint(server.account) {
            Ok(endpoint) => endpoint,
            Err(reason) => return Ok(answered_error(reason)),
        };
        let approved = meta_asked(meta);
        match fetch::call(
            &self.inner.http,
            endpoint,
            &token,
            &target,
            &sent,
            approved,
            &cancel,
        )
        .await
        {
            Ok(result) => Ok(mailbox::explained(result).into()),
            Err(reason) => Ok(answered_error(reason)),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrepareArgs {
    phase: String,
    tool: String,
    #[serde(default)]
    arguments: Value,
    object: Option<String>,
    lang: Option<String>,
    now: Option<u64>,
}

fn prepare_card(args: PrepareArgs) -> Result<Value, String> {
    let server = servers::service_of_tool(&args.tool).ok_or_else(|| "unknown tool".to_owned())?;
    let call = ToolCall {
        id: ToolCallId::new("prepare"),
        plugin_id: PluginId::new("jarvis.google"),
        tool: args.tool,
        arguments: args.arguments,
        decision: Some(Decision::Ask),
        summary: None,
        label: None,
    };
    let lang = match args.lang.as_deref() {
        Some("fr") => Lang::Fr,
        _ => Lang::En,
    };
    let mut out = Map::new();
    if let Some(cards) = server.cards {
        if let Some(refusal) = (cards.refusal)(&call) {
            let (when, reason) = match refusal {
                CallRefusal::Always(reason) => ("always", reason),
                CallRefusal::BeforeCard(reason) => ("before_card", reason),
            };
            out.insert(
                "refusal".to_owned(),
                json!({ "when": when, "reason": reason }),
            );
        }
        if let Some(card) = (cards.card)(&call, args.object.as_deref(), lang) {
            let detail = match card.detail {
                CardDetail::Empty => json!({ "kind": "empty" }),
                CardDetail::Text(text) => json!({ "kind": "text", "text": text }),
                CardDetail::EveryArgument => json!({ "kind": "every_argument" }),
            };
            out.insert(
                "card".to_owned(),
                json!({ "title": card.title, "detail": detail }),
            );
        }
    }
    if let Some(lookup) = servers::lookup_for(&call.tool) {
        out.insert(
            "lookup".to_owned(),
            json!({ "tool": lookup.lookup_tool, "kind": kind_name(lookup.kind) }),
        );
    }
    Ok(Value::Object(out))
}

fn kind_name(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::File => "file",
        ObjectKind::Spreadsheet => "spreadsheet",
        ObjectKind::Document => "document",
        ObjectKind::Presentation => "presentation",
    }
}

fn sign_in(account: &str) -> String {
    format!("The Google account {account} is not linked: the user links it in Fonctions.")
}

fn meta_asked(meta: &MetaObject) -> bool {
    meta.get(MCP_META_ASKED)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn answered_structured(value: Value) -> CallToolResponse {
    let mut result = CallToolResult::success(Vec::new());
    result.structured_content = Some(value);
    result.into()
}

fn answered_error(reason: String) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(reason)]).into()
}

impl ServerHandler for GoogleServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        let cancel = context.ct;
        async move {
            let tools = self.all_tools(&cancel).await.map_err(|reason| {
                ErrorData::internal_error(
                    format!("Google's tools cannot be listed: {reason}"),
                    None,
                )
            })?;
            Ok(ListToolsResult::with_all_items(tools))
        }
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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{PrepareArgs, prepare_card};

    fn card_args(tool: &str, arguments: Value, object: Option<&str>, lang: &str) -> PrepareArgs {
        PrepareArgs {
            phase: "card".to_owned(),
            tool: tool.to_owned(),
            arguments,
            object: object.map(str::to_owned),
            lang: Some(lang.to_owned()),
            now: None,
        }
    }

    #[test]
    fn a_card_phase_prepares_the_refusal_card_and_lookup_strictly() {
        let created = prepare_card(card_args(
            "create_file",
            json!({ "title": "Notes.txt", "textContent": "Bonjour" }),
            None,
            "fr",
        ))
        .expect("a prepared card");
        assert_eq!(
            created,
            json!({
                "card": {
                    "title": "Créer le fichier « Notes.txt »",
                    "detail": { "kind": "text", "text": "Bonjour" },
                },
            })
        );

        let refused = prepare_card(card_args(
            "trash_file",
            json!({}),
            Some("Contrat.pdf"),
            "en",
        ))
        .expect("a refusal");
        assert_eq!(refused["refusal"]["when"], "before_card");
        assert!(
            refused["refusal"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("fileId"))
        );
        assert_eq!(
            refused["lookup"],
            json!({ "tool": "get_file_metadata", "kind": "file" })
        );
        assert!(refused.get("card").is_none());

        let docs = prepare_card(card_args(
            "append_to_doc",
            json!({ "documentId": "d1", "text": "Suite" }),
            Some("Compte rendu"),
            "fr",
        ))
        .expect("a docs card");
        assert_eq!(
            docs["lookup"],
            json!({ "tool": "read_doc", "kind": "document" })
        );
        assert_eq!(
            docs["card"]["title"],
            "Ajouter du texte à la fin de « Compte rendu » (premier onglet)"
        );

        let invalid = prepare_card(card_args(
            "append_values",
            json!({ "spreadsheetId": "s1", "range": "A1", "values": [["=1+1"]] }),
            Some("Budget"),
            "en",
        ))
        .expect("a refusal");
        assert_eq!(invalid["refusal"]["when"], "always");
        assert!(invalid.get("card").is_none());
    }
}
