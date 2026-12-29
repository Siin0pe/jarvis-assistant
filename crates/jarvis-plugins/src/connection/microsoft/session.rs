//! A connected Outlook account as the core sees it: a session in memory, with
//! no MCP server behind it (ADR-0189).

use async_trait::async_trait;
use jarvis_protocol::connection::outlook::{CREATE_EVENT, SEND_MESSAGE, UPDATE_EVENT};
use jarvis_protocol::{
    AccountAddress, CallCard, CallRefusal, Lang, McpSession, ProcessExit, ToolCall, ToolContent,
    ToolOutcome, ToolResult, ToolSpec, TurnId,
};
use jiff::tz::TimeZone;
use tokio_util::sync::CancellationToken;

use super::aliases::Aliases;
use super::calendar;
use super::graph::Graph;
use super::service::Service;
use super::tools;

pub(super) struct OutlookSession {
    service: Service,
    tools: Vec<ToolSpec>,
    account: Option<AccountAddress>,
    graph: Graph,
    aliases: Aliases,
    stop: CancellationToken,
}

impl OutlookSession {
    pub(super) fn new(service: Service, graph: Graph, account: Option<AccountAddress>) -> Self {
        let tools = match service {
            Service::Mailbox => tools::specs(),
            Service::Calendar => calendar::specs(),
        };
        Self {
            service,
            tools,
            account,
            graph,
            aliases: Aliases::new(service.id_prefix()),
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
            // A sending or a change cut short may already have been made.
            let cut = |why: &str| match call.tool.as_str() {
                SEND_MESSAGE => format!("{why} {}", tools::MAYBE_SENT),
                CREATE_EVENT | UPDATE_EVENT => format!("{why} {}", calendar::MAYBE_CHANGED),
                _ => why.to_owned(),
            };
            let run = async {
                match self.service {
                    Service::Mailbox => {
                        tools::run(&self.graph, &self.aliases, &call.tool, &call.arguments)
                            .await
                            .map(calendar::Done::from)
                    }
                    Service::Calendar => {
                        let zone = TimeZone::system();
                        calendar::run(
                            &self.graph,
                            &self.aliases,
                            &zone,
                            &call.tool,
                            &call.arguments,
                        )
                        .await
                    }
                }
            };
            tokio::select! {
                biased;
                () = cancel.cancelled() => Err(cut("The call was cancelled.")),
                () = self.stop.cancelled() => Err(cut("Outlook is disconnected.")),
                done = run => done,
            }
        };
        let (text, outcome, names) = match done {
            Ok(done) => (done.text, ToolOutcome::Done, done.names),
            Err(reason) => (reason, ToolOutcome::Failed, None),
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
            names,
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
