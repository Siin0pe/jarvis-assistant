//! The MCP side: the tools, their arguments from the model, their results.

use std::sync::Arc;

use parking_lot::Mutex;
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorData, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::quiz::QuizStore;

mod answers;
mod calls;
mod tools;

use self::calls::dispatch;
use self::tools::tools;
pub use self::tools::{
    QUIZ_ANSWER, QUIZ_SCORE, QUIZ_START, READ_COURSE, WRITE_EXERCISES, WRITE_SHEET,
};

/// The study plugin's MCP server.
#[derive(Debug, Clone, Default)]
pub struct StudyServer {
    /// The quizzes kept in memory, under one lock. A quiz call takes it for a
    /// few steps and never holds it across an await.
    quizzes: Arc<Mutex<QuizStore>>,
}

impl ServerHandler for StudyServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        dispatch(request, &self.quizzes, context.ct).await
    }
}
