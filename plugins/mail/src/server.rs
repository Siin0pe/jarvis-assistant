//! The MCP side: the tools, their arguments from the model, and the
//! plugin's record of rules and sorts.

use std::future::Future;
use std::io;
use std::path::PathBuf;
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
use tokio::sync::Mutex;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::account::Account;
use crate::book::{self, Book};
use crate::error::MailError;
use crate::imap::ImapMailbox;
use crate::mailbox::{Mailbox, Session};
use crate::names::MailTool;

mod args;
mod read;
mod sort;
mod tools;

/// The most time a call spends on the mail server: a tool's time (spec
/// §6.2), after which the core gives up on the call anyway.
pub(crate) const CALL_LIMIT: Duration = Duration::from_secs(30);

/// Whether the plugin can reach a mailbox.
enum Access {
    Ready(Arc<dyn Mailbox>),
    NoAccount,
    /// A setting that is set but not usable, as its error says.
    Unusable(String),
}

struct Inner {
    access: Access,
    folder: PathBuf,
    book: Arc<Mutex<Book>>,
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
    /// The server over the record of `folder`, reaching `account` over IMAP.
    /// A missing or unusable account leaves the rules usable and makes the
    /// mailbox tools say what to set.
    ///
    /// # Errors
    ///
    /// [`MailError`] when the plugin's file cannot be read.
    pub fn open(
        folder: impl Into<PathBuf>,
        account: Result<Option<Account>, MailError>,
    ) -> Result<Self, MailError> {
        let access = match account {
            Ok(Some(account)) => Access::Ready(Arc::new(ImapMailbox::new(account))),
            Ok(None) => Access::NoAccount,
            Err(error) => Access::Unusable(error.to_string()),
        };
        Self::with_access(folder.into(), access)
    }

    /// The server over a simulated mailbox, for the tests.
    #[cfg(test)]
    pub(crate) fn with_mailbox(
        folder: PathBuf,
        mailbox: Arc<dyn Mailbox>,
    ) -> Result<Self, MailError> {
        Self::with_access(folder, Access::Ready(mailbox))
    }

    fn with_access(folder: PathBuf, access: Access) -> Result<Self, MailError> {
        let book = book::load(&folder)?;
        Ok(Self {
            inner: Arc::new(Inner {
                access,
                folder,
                book: Arc::new(Mutex::new(book)),
            }),
        })
    }

    /// Opens a session on the mailbox within `deadline`.
    async fn session(&self, deadline: &Deadline) -> Result<Box<dyn Session>, MailError> {
        match &self.inner.access {
            Access::Ready(mailbox) => deadline.run(mailbox.open()).await,
            Access::NoAccount => Err(MailError::NoAccount),
            Access::Unusable(reason) => Err(MailError::Invalid(reason.clone())),
        }
    }

    /// A copy of the record.
    async fn book(&self) -> Book {
        self.inner.book.lock().await.clone()
    }

    /// Applies `change` to the record and saves it; the record in memory
    /// changes only once it is saved. The save runs in a task of its own
    /// that holds the record's lock, so a call cancelled meanwhile never
    /// lets two saves land out of order.
    async fn change<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut Book) -> Result<T, MailError> + Send + 'static,
    ) -> Result<T, MailError> {
        let mut guard = Arc::clone(&self.inner.book).lock_owned().await;
        let folder = self.inner.folder.clone();
        let task = tokio::spawn(async move {
            let mut next = guard.clone();
            let value = change(&mut next)?;
            let at = folder.clone();
            let saved =
                tokio::task::spawn_blocking(move || book::save(&folder, &next).map(|()| next))
                    .await
                    .map_err(|error| MailError::Io {
                        path: at,
                        source: io::Error::other(error),
                    })??;
            *guard = saved;
            Ok(value)
        });
        task.await.map_err(|error| MailError::Io {
            path: self.inner.folder.clone(),
            source: io::Error::other(error),
        })?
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
            MailTool::Folders => self.folders(&deadline, parse(arguments)?).await,
            MailTool::List => self.list(&deadline, parse(arguments)?).await,
            MailTool::Thread => self.thread(&deadline, parse(arguments)?).await,
            MailTool::Rules => self.rules(parse(arguments)?).await,
            MailTool::RuleAdd => self.rule_add(parse(arguments)?).await,
            MailTool::RuleRemove => self.rule_remove(parse(arguments)?).await,
            MailTool::Sort => self.sort(&deadline, parse(arguments)?).await,
            MailTool::Undo => self.undo(&deadline, parse(arguments)?).await,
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
