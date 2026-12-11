//! `jarvis-echo`, Jarvis's test plugin (JAR-7): a minimal MCP server on
//! stdio that the plugin host's tests start as a real child process. Never
//! shipped.
//!
//! Its tools:
//!
//! - `echo.say { text }` answers `text`;
//! - `echo.turn` answers the turn id it got in `_meta["jarvis/turnId"]`;
//! - `echo.wait` waits until the call is cancelled, then sends the notice
//!   « cancelled »;
//! - `echo.notify { text }` sends a notice with `text`
//!   (`notifications/jarvis/notice`);
//! - `echo.crash` writes « echo crashed on request » on its error output and
//!   exits with code 3.
//!
//! A library besides its binary, so that the application's tests build it
//! as their own program (JAR-175).
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> std::process::ExitCode {
//! jarvis_echo::serve().await
//! # }
//! ```

#![forbid(unsafe_code)]
use std::process::ExitCode;

use jarvis_protocol::{MCP_META_TURN_ID, NoticeLevel, PLUGIN_NOTICE_METHOD, PluginNotice};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, CustomNotification,
    ErrorData, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    ServerNotification, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ServerHandler, ServiceExt};
use serde_json::Value;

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
            ("echo.say", "Answers the text it gets.", &text_argument),
            ("echo.turn", "Answers the turn id it gets.", &no_argument),
            (
                "echo.wait",
                "Waits until the call is cancelled.",
                &no_argument,
            ),
            (
                "echo.notify",
                "Sends a notice with the text.",
                &text_argument,
            ),
            ("echo.crash", "Exits with code 3.", &no_argument),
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
        text: text.to_owned(),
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
        match request.name.as_ref() {
            "echo.say" => Ok(answer(text(&request)?)),
            "echo.turn" => {
                // rmcp moves the request's `_meta` into its context.
                let turn = context
                    .meta
                    .get(MCP_META_TURN_ID)
                    .and_then(Value::as_str)
                    .unwrap_or("none")
                    .to_owned();
                Ok(answer(turn))
            }
            "echo.wait" => {
                context.ct.cancelled().await;
                notify(&context, "cancelled").await?;
                Err(ErrorData::internal_error("cancelled", None))
            }
            "echo.notify" => {
                notify(&context, &text(&request)?).await?;
                Ok(answer("sent"))
            }
            "echo.crash" => crash(),
            other => Err(ErrorData::invalid_params(
                format!("unknown tool {other}"),
                None,
            )),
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
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("echo ended badly: {err}");
            ExitCode::FAILURE
        }
    }
}
