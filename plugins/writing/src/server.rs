//! The MCP side: the tools, their arguments from the model, their results.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use tokio_util::sync::CancellationToken;

use crate::error::WritingError;
use crate::selection::text::selected;
use crate::selection::{Selection, SystemSelection};

mod tools;

/// What a cancelled call answers to the client that stopped reading it.
const CANCELLED: &str = "the call was cancelled";

/// The writing plugin's MCP server.
#[derive(Clone, Debug)]
pub struct WritingServer {
    /// The focused application, a fake in tests and the system in the
    /// application.
    selection: Arc<dyn Selection>,
}

/// One parsed request, so the blocking work takes only typed values.
enum Work {
    /// Read the selected text.
    Get,
    /// Replace the selected text with another.
    Replace(ReplaceArgs),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyArgs {}

/// What `writing.replace_selection` takes: the text the model was shown and
/// the text it wrote.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceArgs {
    /// The selected text, exactly as `writing.get_selection` returned it.
    original: String,
    /// The text that replaces the selection.
    text: String,
}

impl WritingServer {
    /// Builds the server over one selection backend.
    #[must_use]
    pub fn new(selection: impl Selection + 'static) -> Self {
        Self {
            selection: Arc::new(selection),
        }
    }

    /// Builds the server over the system's backend.
    #[must_use]
    pub fn system() -> Self {
        Self::new(SystemSelection::default())
    }

    /// Runs `request`, stopping the work as soon as `cancel` fires: no side
    /// effect starts after the token, and the clipboard is still put back.
    async fn dispatch(
        &self,
        request: CallToolRequestParams,
        cancel: CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let job = match request.name.as_ref() {
            "writing.get_selection" => {
                parse::<EmptyArgs>(request.arguments.unwrap_or_default())?;
                Work::Get
            }
            "writing.replace_selection" => {
                Work::Replace(parse(request.arguments.unwrap_or_default())?)
            }
            other => {
                return Err(ErrorData::invalid_params(
                    format!("unknown tool {other}"),
                    None,
                ));
            }
        };
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let selection = Arc::clone(&self.selection);
        let token = cancel.clone();
        let task = tokio::task::spawn_blocking(move || run(selection.as_ref(), job, &token));
        let result = tokio::select! {
            () = cancel.cancelled() => return Err(cancelled()),
            result = task => result.map_err(|error| {
                ErrorData::internal_error(format!("the writing task failed: {error}"), None)
            })?,
        };
        Ok(match result {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
            Err(WritingError::Cancelled) => return Err(cancelled()),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into(),
        })
    }
}

/// Runs one parsed request on the blocking thread.
fn run(
    selection: &dyn Selection,
    job: Work,
    cancel: &CancellationToken,
) -> Result<String, WritingError> {
    if cancel.is_cancelled() {
        return Err(WritingError::Cancelled);
    }
    match job {
        Work::Get => selected(selection, cancel),
        Work::Replace(args) => {
            selection.replace(&args.original, &args.text, cancel)?;
            Ok("The selected text was replaced.".to_owned())
        }
    }
}

/// Reads a tool's arguments, refusing an unknown field or a wrong shape.
fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ErrorData> {
    serde_json::from_value(Value::Object(arguments))
        .map_err(|error| ErrorData::invalid_params(error.to_string(), None))
}

/// What a cancelled call answers to the client that stopped reading it.
fn cancelled() -> ErrorData {
    ErrorData::internal_error(CANCELLED, None)
}

impl ServerHandler for WritingServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools::tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.dispatch(request, context.ct).await
    }
}

#[cfg(test)]
mod tests;
