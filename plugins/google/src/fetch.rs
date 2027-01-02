//! The short Streamable HTTP client the plugin opens to a Google MCP server
//! with the account's short token.

use std::time::Duration;

use reqwest::redirect::Policy;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ClientCapabilities, ClientConfig,
    ElicitationCapability, FormElicitationCapability, ProtocolVersion, Tool,
};
use rmcp::service::{ClientLifecycleMode, serve_client_with_lifecycle_and_ct};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use crate::approval;

/// How long reaching a Google server may take: 30 s, a tool's time.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// The HTTP client of the plugin's requests: the system's TLS and proxy, no
/// redirect, which would carry a token elsewhere.
pub(crate) struct Http(reqwest::Client);

impl Http {
    /// A client bounded by [`CONNECT_TIMEOUT`], requiring HTTPS unless
    /// `https_only` is false (a test's local address).
    pub(crate) fn new(https_only: bool) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(Policy::none())
            .https_only(https_only)
            .build()
            .map_err(|err| format!("the HTTP client cannot be built: {err}"))?;
        Ok(Self(client))
    }

    pub(crate) fn client(&self) -> &reqwest::Client {
        &self.0
    }
}

/// What Jarvis says of itself as it opens a session: the newest version that
/// opens with `initialize`. rmcp's default is 2026-07-28, which has no
/// `initialize`: Google's servers refuse that command (-32601,
/// « Method not supported »).
fn client_info() -> ClientConfig {
    ClientConfig::default().with_protocol_version(ProtocolVersion::LATEST_WITH_INITIALIZE)
}

/// What it says to a server that may ask an approval form before a change.
fn client_info_with_approval() -> ClientConfig {
    let mut capabilities = ClientCapabilities::default();
    capabilities.elicitation =
        Some(ElicitationCapability::new().with_form(FormElicitationCapability::default()));
    let mut info = client_info();
    info.capabilities = capabilities;
    info
}

/// How a call opens: approvals exist from 2026-07-28 on, which opens with
/// `server/discover`; a server that does not know it opens as before.
fn newest_first() -> ClientLifecycleMode {
    ClientLifecycleMode::Auto {
        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        legacy_version: Some(ProtocolVersion::LATEST_WITH_INITIALIZE),
    }
}

/// Lists the tools of the Google server at `endpoint`, without a token:
/// Google answers `initialize` and `tools/list` before any sign-in.
pub(crate) async fn list_tools(
    http: &Http,
    endpoint: &str,
    cancel: &CancellationToken,
) -> Result<Vec<Tool>, String> {
    let stop = CancellationToken::new();
    // A copy: `rmcp` takes an owned address.
    let config = StreamableHttpClientTransportConfig::with_uri(endpoint.to_owned());
    let transport = StreamableHttpClientTransport::with_client(http.client().clone(), config);
    let running = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            stop.cancel();
            return Err("the call was cancelled".to_owned());
        }
        res = serve_client_with_lifecycle_and_ct(
            client_info(),
            transport,
            ClientLifecycleMode::Initialize,
            stop.child_token(),
        ) => res.map_err(|_err| "the service did not start".to_owned())?,
    };
    let listed = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            stop.cancel();
            return Err("the call was cancelled".to_owned());
        }
        res = running.peer().list_all_tools() => res.map_err(|_err| "the tools could not be listed".to_owned())?,
    };
    stop.cancel();
    Ok(listed)
}

/// Calls `tool` on the Google server at `endpoint` with `token` and
/// `arguments`. A server that asks an approval form runs nothing unless the
/// card was shown (`approved`), and then only once.
pub(crate) async fn call(
    http: &Http,
    endpoint: &str,
    token: &str,
    tool: &str,
    arguments: &Value,
    approved: bool,
    cancel: &CancellationToken,
) -> Result<CallToolResult, String> {
    let args = match arguments {
        Value::Object(map) => Some(map.clone()),
        Value::Null => None,
        _ => return Err("The arguments must be a JSON object.".to_owned()),
    };
    let stop = CancellationToken::new();
    // Copies, here and below: `rmcp` takes owned values.
    let config = StreamableHttpClientTransportConfig::with_uri(endpoint.to_owned())
        .auth_header(token.to_owned());
    let transport = StreamableHttpClientTransport::with_client(http.client().clone(), config);
    let running = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            stop.cancel();
            return Err("The call was cancelled.".to_owned());
        }
        res = serve_client_with_lifecycle_and_ct(
            client_info_with_approval(),
            transport,
            newest_first(),
            stop.child_token(),
        ) => res.map_err(|_err| "the service did not start".to_owned())?,
    };
    let mut params = CallToolRequestParams::new(tool.to_owned());
    params.arguments = args;
    let result = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            stop.cancel();
            return Err("The call was cancelled.".to_owned());
        }
        res = running.peer().call_tool_once(params.clone()) => res.map_err(|_err| "the service did not answer".to_owned())?,
    };
    match result {
        CallToolResponse::Complete(done) => {
            stop.cancel();
            Ok(done)
        }
        CallToolResponse::InputRequired(asked) => {
            let Some(answers) = approval::answers(approved, asked.input_requests) else {
                stop.cancel();
                return Err(approval::NOT_CONFIRMED.to_owned());
            };
            params.input_responses = Some(answers);
            params.request_state = asked.request_state;
            let second = tokio::select! {
                biased;
                () = cancel.cancelled() => {
                    stop.cancel();
                    return Err("The call was cancelled.".to_owned());
                }
                res = running.peer().call_tool_once(params) => res.map_err(|_err| "the service did not answer".to_owned())?,
            };
            stop.cancel();
            match second {
                CallToolResponse::Complete(done) => Ok(done),
                _ => Err(approval::NOT_CONFIRMED.to_owned()),
            }
        }
        _ => {
            stop.cancel();
            Err("The service asked for something only the user can answer.".to_owned())
        }
    }
}
