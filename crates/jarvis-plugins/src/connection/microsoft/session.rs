//! A connected Outlook account as the core sees it: a session in memory, with
//! no MCP server behind it (ADR-0188).

use async_trait::async_trait;
use jarvis_protocol::{
    AccountAddress, Lang, McpSession, ProcessExit, ToolCall, ToolContent, ToolOutcome, ToolResult,
    ToolSpec, TurnId,
};
use tokio_util::sync::CancellationToken;

use super::aliases::Aliases;
use super::graph::Graph;
use super::tools;

pub(super) struct OutlookSession {
    tools: Vec<ToolSpec>,
    account: Option<AccountAddress>,
    graph: Graph,
    aliases: Aliases,
    stop: CancellationToken,
}

impl OutlookSession {
    pub(super) fn new(graph: Graph, account: Option<AccountAddress>) -> Self {
        Self {
            tools: tools::specs(),
            account,
            graph,
            aliases: Aliases::default(),
            stop: CancellationToken::new(),
        }
    }
}

#[async_trait]
impl McpSession for OutlookSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    fn account(&self) -> Option<&AccountAddress> {
        self.account.as_ref()
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        let done = tokio::select! {
            biased;
            () = cancel.cancelled() => Err("the call was cancelled".to_owned()),
            () = self.stop.cancelled() => Err("Outlook is disconnected.".to_owned()),
            done = tools::run(&self.graph, &self.aliases, &call.tool, &call.arguments) => done,
        };
        let (text, outcome) = match done {
            Ok(text) => (text, ToolOutcome::Done),
            Err(reason) => (reason, ToolOutcome::Failed),
        };
        ToolResult {
            // A copy: the result owns the id of the call it answers.
            call_id: call.id.clone(),
            content: vec![ToolContent::Text { text }],
            outcome,
            undo: None,
            receipt: None,
            awaits: None,
            answer: None,
            names: None,
        }
    }

    async fn stopped(&self) -> ProcessExit {
        self.stop.cancelled().await;
        ProcessExit {
            status: "the connection closed".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.stop.cancel();
    }
}
