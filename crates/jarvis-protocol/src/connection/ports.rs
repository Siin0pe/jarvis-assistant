//! The ports of the connections: where they are recorded
//! ([`ConnectionStore`]), where their tokens are kept ([`ConnectionVault`]),
//! and what reaches their servers ([`McpConnector`]). The core's
//! `ConnectionHost` drives them; `jarvis-storage` implements the first two,
//! `jarvis-plugins` the third.

use async_trait::async_trait;

use super::address::ConnectionUrl;
use super::record::{Connection, ConnectionFailure, ConnectionMetadata};
use crate::ids::ConnectionId;
use crate::mcp::McpSession;
use crate::traits::StoreError;
use crate::voice::Lang;

/// Where the connections the user added are recorded: `config.toml`'s
/// `[connections]`, read with `deny_unknown_fields`. Implemented by
/// `jarvis-storage`.
///
/// Small, blocking file I/O: an async caller runs it on a blocking thread.
pub trait ConnectionStore: Send + Sync {
    /// The connections recorded, in the order of their ids.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the file cannot be read or holds a
    /// connection Jarvis cannot read.
    fn connections(&self) -> Result<Vec<Connection>, StoreError>;

    /// Records `connection`, replacing the one of the same id.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn save_connection(&self, connection: &Connection) -> Result<(), StoreError>;

    /// Removes the connection `id`; removing one that is not there does
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be written.
    fn remove_connection(&self, id: &ConnectionId) -> Result<(), StoreError>;
}

/// Where a connection's tokens are kept: the system credential store, never
/// a file nor a log. The value is the connector's own, read back as it was
/// given. Implemented by `jarvis-storage`.
///
/// Blocking: the credential store may wait on the system. An async caller
/// runs it on a blocking thread.
pub trait ConnectionVault: Send + Sync {
    /// The value kept for `id`, `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the credential store cannot be read.
    fn load(&self, id: &ConnectionId) -> Result<Option<String>, StoreError>;

    /// Keeps `value` for `id`, replacing the previous one.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the credential store refuses it.
    fn save(&self, id: &ConnectionId, value: &str) -> Result<(), StoreError>;

    /// Forgets the value kept for `id`; forgetting none does nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the credential store refuses it.
    fn clear(&self, id: &ConnectionId) -> Result<(), StoreError>;
}

/// Why a connector could not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConnectError {
    /// The server needs a sign-in, and no token it accepts is kept:
    /// [`McpConnector::authorize`] asks for one.
    #[error("the server asks for a sign-in")]
    AuthorizationRequired,
    /// It failed. `detail` is for the log: it never holds a token or what a
    /// tool returned, and the user is told `failure` alone.
    #[error("{failure:?}: {detail}")]
    Failed {
        /// Why, for the user.
        failure: ConnectionFailure,
        /// What went wrong, for the log.
        detail: String,
    },
}

/// Reaches the connections' MCP servers over Streamable HTTP, and signs in
/// to them with the authorization of the MCP specification.
#[async_trait]
pub trait McpConnector: Send + Sync {
    /// Whether this build can sign in to `url`: `false` for a server that
    /// only knows clients registered by hand when the build was made
    /// without Jarvis's. Such a server is not offered.
    fn can_sign_in(&self, url: &ConnectionUrl) -> bool;

    /// Reads what `url` publishes about its sign-in, without signing in.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] when the server cannot be reached or its
    /// metadata cannot be read.
    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError>;

    /// Connects to `connection`'s server with the tokens kept for it, if
    /// any, completes MCP's initialization and lists its tools. Opens no
    /// browser: a server that asks for a sign-in gives
    /// [`ConnectError::AuthorizationRequired`].
    ///
    /// Cancel safe: a connection the caller stops waiting for is closed.
    /// The connector sets no overall time limit; the caller does.
    ///
    /// # Errors
    ///
    /// [`ConnectError::AuthorizationRequired`], or
    /// [`ConnectError::Failed`] when the server cannot be reached or does
    /// not complete the initialization or the tool list.
    async fn connect(&self, connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError>;

    /// Signs in to `connection`'s server: opens its authorization server's
    /// page in the browser, waits for the answer on a local address, and
    /// keeps the tokens in the [`ConnectionVault`]. The page Jarvis shows
    /// in the browser at the end is in `lang`.
    ///
    /// Cancel safe: a sign-in the caller stops waiting for closes the local
    /// address and keeps nothing.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] when the sign-in cannot start, is refused,
    /// or is left unanswered too long.
    async fn authorize(&self, connection: &Connection, lang: Lang) -> Result<(), ConnectError>;

    /// Forgets the tokens kept for `connection` (signed out).
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] with
    /// [`ConnectionFailure::VaultUnavailable`] when the credential store
    /// refuses.
    async fn forget(&self, connection: &Connection) -> Result<(), ConnectError>;
}
