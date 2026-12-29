//! The MCP side: the tools, their arguments from the model, their results.

use jarvis_protocol::{Lang, MCP_META_LANG};
use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ErrorData, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::StudyError;
use crate::quiz::QuizStore;

mod answers;
mod calls;
mod record;
mod tools;

use self::record::Record;

use self::calls::dispatch;
use self::tools::tools;
pub use self::tools::{
    QUIZ_ANSWER, QUIZ_SCORE, QUIZ_START, READ_COURSE, WRITE_EXERCISES, WRITE_SHEET,
};

/// The study plugin's MCP server.
#[derive(Debug, Clone)]
pub struct StudyServer {
    /// The quizzes kept in memory, under one lock. A quiz call takes it for a
    /// few steps and never holds it across an await.
    quizzes: Arc<Mutex<QuizStore>>,
    /// The revision cards, kept in the plugin's folder.
    cards: Arc<Record>,
}

impl StudyServer {
    /// The server over the revision cards of `folder`.
    ///
    /// # Errors
    ///
    /// [`StudyError`] when the cards' file cannot be read or is not one
    /// this build can use.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, StudyError> {
        Ok(Self {
            quizzes: Arc::new(Mutex::new(QuizStore::default())),
            cards: Arc::new(Record::open(folder.into())?),
        })
    }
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
        // ADR-0169: the language of the request, for a call that names none.
        let turn_language = context
            .meta
            .get(MCP_META_LANG)
            .and_then(serde_json::Value::as_str)
            .and_then(Lang::from_code);
        dispatch(
            request,
            &self.quizzes,
            &self.cards,
            context.ct,
            turn_language,
        )
        .await
    }
}
