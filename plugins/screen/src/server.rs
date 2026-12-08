//! The MCP server the plugin host starts: one tool, `screen.look`.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorData, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::capture::Capturer;
use crate::look;

/// The screen plugin's MCP server.
pub(crate) struct Screen {
    /// What takes the screenshot; a fake in tests, Windows Graphics Capture
    /// in the application.
    capturer: Arc<dyn Capturer>,
}

impl Screen {
    /// Builds the server over `capturer`.
    pub(crate) fn new(capturer: impl Capturer + 'static) -> Self {
        Self {
            capturer: Arc::new(capturer),
        }
    }

    /// The one tool the model may call.
    fn tools() -> Vec<Tool> {
        vec![Tool::new(
            "screen.look",
            "Looks at a zone of the primary screen and returns its image to the model. \
             Omit x, y, width and height to look at the whole primary screen.",
            look::schema(),
        )]
    }
}

impl ServerHandler for Screen {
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
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        match request.name.as_ref() {
            "screen.look" => {
                // Capturing blocks the current thread: Windows runs a message
                // loop and the frame is read on the capture thread, so the work
                // goes to the blocking pool, never to an async thread.
                let capturer = Arc::clone(&self.capturer);
                let arguments = request.arguments;
                let result = tokio::task::spawn_blocking(move || {
                    look::look(capturer.as_ref(), arguments.as_ref())
                })
                .await
                .map_err(|err| {
                    ErrorData::internal_error(format!("the capture task failed: {err}"), None)
                })?;
                Ok(result.into())
            }
            other => Err(ErrorData::invalid_params(
                format!("unknown tool {other}"),
                None,
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_takes_an_optional_zone_and_no_other_field() {
        let tools = Screen::tools();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "screen.look");
        assert_eq!(
            tools[0].input_schema["additionalProperties"],
            serde_json::json!(false)
        );
        assert_eq!(
            tools[0].input_schema["properties"]["width"]["minimum"],
            serde_json::json!(1)
        );
        assert!(tools[0].input_schema.get("required").is_none());
    }
}
