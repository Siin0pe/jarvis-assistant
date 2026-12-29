//! A connected Outlook account as the core sees it: a session in memory, with
//! no MCP server behind it (ADR-0189).

use async_trait::async_trait;
use jarvis_protocol::connection::outlook::SEND_MESSAGE;
use jarvis_protocol::{
    AccountAddress, CallCard, CallRefusal, Lang, McpSession, ProcessExit, ToolCall, ToolContent,
    ToolOutcome, ToolResult, ToolSpec, TurnId,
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

    /// Nothing is refused from the arguments alone: Outlook's cards show
    /// every one of them.
    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        let done = if cancel.is_cancelled() {
            Err("The call was cancelled.".to_owned())
        } else if self.stop.is_cancelled() {
            Err("Outlook is disconnected.".to_owned())
        } else {
            // A sending cut short may already have left.
            let cut = |why: &str| {
                if call.tool == SEND_MESSAGE {
                    format!("{why} {}", tools::MAYBE_SENT)
                } else {
                    why.to_owned()
                }
            };
            tokio::select! {
                biased;
                () = cancel.cancelled() => Err(cut("The call was cancelled.")),
                () = self.stop.cancelled() => Err(cut("Outlook is disconnected.")),
                done = tools::run(&self.graph, &self.aliases, &call.tool, &call.arguments) => done,
            }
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
