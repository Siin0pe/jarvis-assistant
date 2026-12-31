//! `jarvis-echo`, Jarvis's test plugin: a minimal MCP server on
//! stdio that the plugin host's tests start as a real child process. Never
//! shipped.
//!
//! Its tools:
//!
//! - `echo.say { text }` answers `text`;
//! - `echo.turn` answers the turn id it got in `_meta["jarvis/turnId"]`;
//! - `echo.account` answers the ids and lengths of the account tokens it got
//!   in `_meta["jarvis/accounts"]`;
//! - `echo.wait` waits until the call is cancelled, then sends the notice
//!   « cancelled »;
//! - `echo.notify { text }` sends a notice with `text`
//!   (`notifications/jarvis/notice`);
//! - `echo.crash` writes « echo crashed on request » on its error output and
//!   exits with code 3.
//!
//! With `JARVIS_ECHO_LINGER_MS` set, it waits that long after the client
//! leaves before it exits, as a plugin that saves its state does.
//!
//! A library besides its binary, so that the application's tests build it
//! as their own program.
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> std::process::ExitCode {
//! jarvis_echo::serve().await
//! # }
//! ```

#![forbid(unsafe_code)]
use jarvis_protocol_derive::WireName;
use serde::Deserialize;
use std::process::ExitCode;

use jarvis_protocol::{
    Localized, MCP_META_ACCOUNTS, MCP_META_TURN_ID, NoticeLevel, PLUGIN_NOTICE_METHOD, PluginNotice,
};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, CustomNotification,
    ErrorData, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    ServerNotification, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ServerHandler, ServiceExt};
use serde_json::Value;

/// The test tools' names, each written once: read by the list and the
/// dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name")]
enum EchoTool {
    #[serde(rename = "echo.say")]
    Say,
    #[serde(rename = "echo.turn")]
    Turn,
    #[serde(rename = "echo.account")]
    Account,
    #[serde(rename = "echo.wait")]
    Wait,
    #[serde(rename = "echo.notify")]
    Notify,
    #[serde(rename = "echo.crash")]
    Crash,
}

/// How long to wait, in milliseconds, after the client leaves and before
/// exiting.
pub const LINGER_ENV: &str = "JARVIS_ECHO_LINGER_MS";

/// The exit code of `echo.crash`.
const CRASH_CODE: i32 = 3;

/// The test server.
#[derive(Debug, Clone, Copy)]
struct Echo;

impl Echo {
    fn tools() -> Vec<Tool> {
        let text_argument = rmcp::object!({
            "type": "object",
            "properties": { "text": { "type": "string" } },
            "required": ["text"]
        });
        let no_argument = rmcp::object!({ "type": "object" });
        [
            (
                EchoTool::Say.name(),
                "Answers the text it gets.",
                &text_argument,
            ),
            (
                EchoTool::Turn.name(),
                "Answers the turn id it gets.",
                &no_argument,
            ),
            (
                EchoTool::Account.name(),
                "Answers the account tokens' ids and lengths.",
                &no_argument,
            ),
            (
                EchoTool::Wait.name(),
                "Waits until the call is cancelled.",
                &no_argument,
            ),
            (
                EchoTool::Notify.name(),
                "Sends a notice with the text.",
                &text_argument,
            ),
            (EchoTool::Crash.name(), "Exits with code 3.", &no_argument),
        ]
        .into_iter()
        .map(|(name, description, schema)| Tool::new(name, description, schema.clone()))
        .collect()
    }
}

/// The `text` argument, or an error for the client.
fn text(request: &CallToolRequestParams) -> Result<String, ErrorData> {
    request
        .arguments
        .as_ref()
        .and_then(|arguments| arguments.get("text"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| ErrorData::invalid_params("text is missing", None))
}

/// Sends a notice with `text` to Jarvis.
async fn notify(context: &RequestContext<RoleServer>, text: &str) -> Result<(), ErrorData> {
    // Written from the protocol's type: the wire format is the host's.
    let notice = PluginNotice {
        level: NoticeLevel::Info,
        text: Localized::en_fr(text, text),
        spoken: false,
        actions: Vec::new(),
        tag: None,
    };
    let params = serde_json::to_value(notice)
        .map_err(|err| ErrorData::internal_error(err.to_string(), None))?;
    let notice = CustomNotification::new(PLUGIN_NOTICE_METHOD, Some(params));
    context
        .peer
        .send_notification(ServerNotification::CustomNotification(notice))
        .await
        .map_err(|err| ErrorData::internal_error(err.to_string(), None))
}

/// Writes a last line on the error output, as a crashing server may, and
/// exits.
#[expect(
    clippy::print_stderr,
    reason = "the line the host keeps as the crash's last error line"
)]
fn crash() -> ! {
    eprintln!("echo crashed on request");
    std::process::exit(CRASH_CODE)
}

fn answer(text: impl Into<String>) -> CallToolResponse {
    CallToolResult::success(vec![ContentBlock::text(text)]).into()
}

impl ServerHandler for Echo {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(Self::tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tool) = EchoTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name),
                None,
            ));
        };
        match tool {
            EchoTool::Say => Ok(answer(text(&request)?)),
            EchoTool::Turn => {
                // rmcp moves the request's `_meta` into its context.
                let turn = context
                    .meta
                    .get(MCP_META_TURN_ID)
                    .and_then(Value::as_str)
                    .unwrap_or("none")
                    .to_owned();
                Ok(answer(turn))
            }
            EchoTool::Account => {
                let Some(accounts) = context
                    .meta
                    .get(MCP_META_ACCOUNTS)
                    .and_then(Value::as_object)
                else {
                    return Ok(answer("none"));
                };
                let parts: Vec<String> = accounts
                    .iter()
                    .map(|(id, token)| {
                        let len = token.as_str().map_or(0, str::len);
                        format!("{id}:{len}")
                    })
                    .collect();
                Ok(answer(parts.join(",")))
            }
            EchoTool::Wait => {
                context.ct.cancelled().await;
                notify(&context, "cancelled").await?;
                Err(ErrorData::internal_error("cancelled", None))
            }
            EchoTool::Notify => {
                notify(&context, &text(&request)?).await?;
                Ok(answer("sent"))
            }
            EchoTool::Crash => crash(),
        }
    }
}

/// Serves the test plugin on the standard input and output, until the client
/// leaves.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
pub async fn serve() -> ExitCode {
    let running = match Echo.serve(rmcp::transport::stdio()).await {
        Ok(running) => running,
        Err(err) => {
            eprintln!("echo could not start: {err}");
            return ExitCode::FAILURE;
        }
    };
    let ended = running.waiting().await;
    if let Some(ms) = std::env::var(LINGER_ENV)
        .ok()
        .and_then(|ms| ms.parse().ok())
    {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
    }
    match ended {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("echo ended badly: {err}");
            ExitCode::FAILURE
        }
    }
}
