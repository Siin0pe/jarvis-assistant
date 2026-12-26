//! The MCP side: the tools, their arguments from the model, their results.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::action::Action;
use crate::command::{act, playing};
use crate::players::{Players, SystemPlayers};

mod tools;

use tools::MusicTool;

/// The music plugin's MCP server, over the system's players or a test's.
#[derive(Debug)]
pub struct MusicServer<P> {
    players: Arc<P>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayerArgs {
    player: Option<String>,
}

impl MusicServer<SystemPlayers> {
    /// Builds the server over the system's players.
    #[must_use]
    pub fn system() -> Self {
        Self::new(SystemPlayers::default())
    }
}

impl<P: Players> MusicServer<P> {
    /// Builds the server over `players`.
    #[must_use]
    pub fn new(players: P) -> Self {
        Self {
            players: Arc::new(players),
        }
    }

    /// Runs `request`, dropped as soon as `cancel` fires: nothing is asked of
    /// a player after it.
    async fn dispatch(
        &self,
        request: CallToolRequestParams,
        cancel: CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tool) = MusicTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name),
                None,
            ));
        };
        let arguments = request.arguments.unwrap_or_default();
        let action = match tool {
            MusicTool::Playing => None,
            MusicTool::Play => Some(Action::Play),
            MusicTool::Pause => Some(Action::Pause),
            MusicTool::Next => Some(Action::Next),
            MusicTool::Previous => Some(Action::Previous),
        };
        let work = async {
            match action {
                None => {
                    parse_json_object::<NoArgs>(arguments)?;
                    Ok(playing(self.players.as_ref()).await)
                }
                Some(action) => {
                    let args = parse_json_object::<PlayerArgs>(arguments)?;
                    Ok(act(self.players.as_ref(), action, args.player.as_deref()).await)
                }
            }
        };
        let done = tokio::select! {
            biased;
            () = cancel.cancelled() => {
                return Err(ErrorData::internal_error("the call was cancelled", None));
            }
            done = work => done?,
        };
        Ok(match done {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into(),
        })
    }
}

impl<P: Players> ServerHandler for MusicServer<P> {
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
