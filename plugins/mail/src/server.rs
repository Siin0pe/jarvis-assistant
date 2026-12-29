//! The MCP side: the tools and their arguments from the model.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::account::Account;
use crate::discovery::{ServerDirectory, Thunderbird};
use crate::error::{MailError, Proposal};
use crate::imap::ImapMailbox;
use crate::mailbox::{Mailbox, Session};
use crate::names::MailTool;
use crate::outbox::Outbox;
use crate::smtp::SmtpOutbox;

mod args;
mod read;
mod tools;
mod write;

/// The most time a call spends on the mail server: a tool's time (30 s, spec
/// §6.2) less a margin, so the plugin's answer, « may have been sent » above
/// all, arrives before the core gives up on the call.
pub(crate) const CALL_LIMIT: Duration = Duration::from_secs(27);
const _: () = assert!(CALL_LIMIT.as_secs() < 30);

/// Whether the plugin can reach a mailbox.
enum Access {
    Ready(Arc<dyn Mailbox>),
    NoAccount,
    /// The settings name no IMAP server; the domain asks autoconfig when a
    /// tool is called.
    MissingServer,
    /// A setting that is set but not usable, as its error says.
    Unusable(String),
}

/// Whether the plugin can send a mail.
enum Sending {
    Ready(Arc<dyn Outbox>),
    /// The account is set, its SMTP server is not.
    NotSet,
    /// No account, or one that is not usable: [`Access`] says why.
    NoAccount,
}

struct Inner {
    access: Access,
    sending: Sending,
    discovery: Arc<dyn ServerDirectory>,
    /// The address's domain, kept when no IMAP server is typed.
    domain: Option<String>,
}

/// The mail plugin's MCP server.
#[derive(Clone)]
pub struct MailServer {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for MailServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailServer").finish_non_exhaustive()
    }
}

impl MailServer {
    /// The server reaching `account` over IMAP and SMTP. A missing or
    /// unusable account makes the tools say what to set.
    #[must_use]
    pub fn new(account: Result<Option<Account>, MailError>) -> Self {
        Self::with_discovery(account, Arc::new(Thunderbird::new()))
    }

    fn with_discovery(
        account: Result<Option<Account>, MailError>,
        discovery: Arc<dyn ServerDirectory>,
    ) -> Self {
        match account {
            Ok(Some(mut account)) => {
                let sending = match SmtpOutbox::new(&account) {
                    Some(outbox) => Sending::Ready(Arc::new(outbox)),
                    None => Sending::NotSet,
                };
                let domain = account.domain.take();
                let access = if account.host.is_some() {
                    Access::Ready(Arc::new(ImapMailbox::new(account)))
                } else {
                    Access::MissingServer
                };
                Self::with_access(access, sending, discovery, domain)
            }
            Ok(None) => Self::with_access(Access::NoAccount, Sending::NoAccount, discovery, None),
            Err(error) => Self::with_access(
                Access::Unusable(error.to_string()),
                Sending::NoAccount,
                discovery,
                None,
            ),
        }
    }

    /// The server over a simulated mailbox and outbox, for the tests.
    #[cfg(test)]
    pub(crate) fn with_mailbox(mailbox: Arc<dyn Mailbox>, outbox: Option<Arc<dyn Outbox>>) -> Self {
        let sending = outbox.map_or(Sending::NotSet, Sending::Ready);
        Self::with_access(
            Access::Ready(mailbox),
            sending,
            Arc::new(Thunderbird::new()),
            None,
        )
    }

    /// The server with its account from the settings and a directory of its
    /// own, for the tests.
    #[cfg(test)]
    pub(crate) fn with_directory(
        account: Result<Option<Account>, MailError>,
        directory: Arc<dyn ServerDirectory>,
    ) -> Self {
        Self::with_discovery(account, directory)
    }

    fn with_access(
        access: Access,
        sending: Sending,
        discovery: Arc<dyn ServerDirectory>,
        domain: Option<String>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                access,
                sending,
                discovery,
                domain,
            }),
        }
    }

    /// The servers Thunderbird's autoconfig proposes for the account's
    /// domain, none when the database answers nothing usable or the call ends
    /// first.
    async fn proposal(&self, deadline: &Deadline) -> Result<Proposal, MailError> {
        let Some(domain) = self.inner.domain.as_deref() else {
            return Ok(Proposal::default());
        };
        let found = deadline
            .run(async { Ok::<_, MailError>(self.inner.discovery.servers(domain).await) })
            .await;
        match found {
            Ok(proposal) => Ok(proposal.unwrap_or_default()),
            Err(MailError::Cancelled) => Err(MailError::Cancelled),
            Err(_) => Ok(Proposal::default()),
        }
    }

    /// Opens a session on the mailbox within `deadline`.
    async fn session(&self, deadline: &Deadline) -> Result<Box<dyn Session>, MailError> {
        match &self.inner.access {
            Access::Ready(mailbox) => deadline.run(mailbox.open()).await,
            Access::NoAccount => Err(MailError::NoAccount),
            Access::MissingServer => Err(MailError::NoServer {
                proposed: self.proposal(deadline).await?.to_string(),
            }),
            Access::Unusable(reason) => Err(MailError::Invalid(reason.clone())),
        }
    }

    /// What sends the account's mails.
    async fn outbox(&self, deadline: &Deadline) -> Result<Arc<dyn Outbox>, MailError> {
        match (&self.inner.sending, &self.inner.access) {
            (Sending::Ready(outbox), _) => Ok(Arc::clone(outbox)),
            (Sending::NotSet, Access::MissingServer) => Err(MailError::NoSender {
                proposed: self.proposal(deadline).await?.to_string(),
            }),
            (Sending::NotSet, _) => Err(MailError::NoSender {
                proposed: String::new(),
            }),
            (Sending::NoAccount, Access::Unusable(reason)) => {
                Err(MailError::Invalid(reason.clone()))
            }
            (Sending::NoAccount, _) => Err(MailError::NoAccount),
        }
    }
}

impl ServerHandler for MailServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools::list())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        let Some(tool) = MailTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name.as_ref()),
                None,
            ));
        };
        let deadline = Deadline::new(context.ct.clone());
        let done = match tool {
            MailTool::List => self.list(&deadline, parse(arguments)?).await,
            MailTool::Thread => self.thread(&deadline, parse(arguments)?).await,
            MailTool::Send => self.send(&deadline, parse(arguments)?).await,
        };
        match done {
            Ok(text) => Ok(CallToolResult::success(vec![ContentBlock::text(text)]).into()),
            Err(MailError::Cancelled) => Err(ErrorData::internal_error("cancelled", None)),
            Err(error) => {
                Ok(CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into())
            }
        }
    }
}

/// Appends `piece` to `text` on a line of its own.
fn line(text: &mut String, piece: std::fmt::Arguments<'_>) {
    text.push('\n');
    text.push_str(&piece.to_string());
}

fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ErrorData> {
    parse_json_object(arguments)
}

/// A call's end: its cancellation, and [`CALL_LIMIT`] from its start.
pub(crate) struct Deadline {
    cancel: CancellationToken,
    at: Instant,
}

impl Deadline {
    fn new(cancel: CancellationToken) -> Self {
        Self {
            cancel,
            at: Instant::now() + CALL_LIMIT,
        }
    }

    /// A call that ends `limit` from now.
    #[cfg(test)]
    fn within(limit: Duration) -> Self {
        Self {
            cancel: CancellationToken::new(),
            at: Instant::now() + limit,
        }
    }

    /// Runs `work` until the call ends.
    async fn run<T>(
        &self,
        work: impl Future<Output = Result<T, MailError>>,
    ) -> Result<T, MailError> {
        tokio::select! {
            () = self.cancel.cancelled() => Err(MailError::Cancelled),
            done = tokio::time::timeout_at(self.at, work) => done.unwrap_or(Err(MailError::Slow {
                seconds: CALL_LIMIT.as_secs(),
            })),
        }
    }

    /// Logs out of `session`, within the call's time.
    async fn close(&self, session: Box<dyn Session>) {
        let closed = self
            .run(async {
                session.close().await;
                Ok(())
            })
            .await;
        if let Err(error) = closed {
            // The connection drops with the session either way.
            drop(error);
        }
    }
}

#[cfg(test)]
mod tests;
