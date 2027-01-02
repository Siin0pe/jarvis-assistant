//! The fake servers a search asks: what each address does when reached.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    CallCard, CallRefusal, ClientRegistration, ConnectError, Connection, ConnectionAuthorization,
    ConnectionFailure, ConnectionMetadata, ConnectionUrl, Lang, McpConnector, McpSession,
    ProcessExit, ToolCall, ToolResult, ToolSpec, TurnId,
};
use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// How one address behaves.
#[derive(Debug, Clone, Copy, Default)]
pub(super) enum Server {
    /// Opens a session.
    #[default]
    Open,
    /// Asks for a sign-in, and its host publishes where.
    Account,
    /// Asks for a sign-in and publishes nothing.
    AccountUnpublished,
    /// Asks for a sign-in no client can register for.
    AccountUnregistrable,
    /// Not an MCP server: an ordinary site, or a dead path, whose host may
    /// still publish a sign-in page.
    NotMcp,
    /// Never answers.
    Silent,
}

#[derive(Default)]
pub(super) struct Servers {
    pub(super) by_url: BTreeMap<String, Server>,
    pub(super) can_sign_in: Option<bool>,
    pub(super) connected: Mutex<Vec<String>>,
    pub(super) sessions: Arc<Mutex<Vec<CancellationToken>>>,
    pub(super) reached: Notify,
}

struct Session(CancellationToken);

#[async_trait]
impl McpSession for Session {
    fn tools(&self) -> &[ToolSpec] {
        &[]
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(
        &self,
        _turn: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        crate::agent::error_result(&call.id, "a search calls no tool".to_owned())
    }

    async fn stopped(&self) -> ProcessExit {
        self.0.cancelled().await;
        ProcessExit {
            status: "closed".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.0.cancel();
    }
}

#[async_trait]
impl McpConnector for Servers {
    fn can_sign_in(&self, _url: &ConnectionUrl) -> bool {
        self.can_sign_in.unwrap_or(true)
    }

    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        let server = self.by_url.get(url.as_str()).copied().unwrap_or_default();
        let publishes = !matches!(server, Server::AccountUnpublished);
        let registration = if matches!(server, Server::AccountUnregistrable) {
            ClientRegistration::Unsupported
        } else {
            ClientRegistration::Dynamic
        };
        Ok(ConnectionMetadata {
            url: url.clone(),
            authorization: publishes.then(|| ConnectionAuthorization {
                issuer: None,
                scopes: Vec::new(),
                registration,
            }),
        })
    }

    async fn connect(&self, connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        let url = connection.url().unwrap().as_str().to_owned();
        self.connected.lock().push(url.clone());
        self.reached.notify_one();
        match self.by_url.get(&url).copied().unwrap_or_default() {
            Server::Open => {
                let gone = CancellationToken::new();
                self.sessions.lock().push(gone.clone());
                Ok(Box::new(Session(gone)))
            }
            Server::Account | Server::AccountUnpublished | Server::AccountUnregistrable => {
                Err(ConnectError::AuthorizationRequired)
            }
            Server::NotMcp => Err(ConnectError::Failed {
                failure: ConnectionFailure::NotMcp,
                detail: "not MCP".to_owned(),
            }),
            Server::Silent => std::future::pending().await,
        }
    }

    async fn authorize(&self, _connection: &Connection, _lang: Lang) -> Result<(), ConnectError> {
        panic!("a search opens no browser");
    }

    async fn forget(&self, _connection: &Connection) -> Result<(), ConnectError> {
        panic!("a search keeps no token to forget");
    }
}
