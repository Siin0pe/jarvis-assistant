//! The ports of the connections: where they are recorded
//! ([`ConnectionStore`]), where their tokens are kept ([`ConnectionVault`]),
//! and what reaches their servers ([`McpConnector`]). The core's
//! `ConnectionHost` drives them; `jarvis-storage` implements the first two,
//! `jarvis-plugins` the third.

use async_trait::async_trait;

use tokio_util::sync::CancellationToken;

use super::account::AccountToken;
use super::address::{ConnectionArgument, ConnectionCommand, ConnectionEnvName, ConnectionUrl};
use super::record::{Connection, ConnectionFailure, ConnectionMetadata};
use crate::ids::{AccountId, ConnectionId, PluginId};
use crate::mcp::McpSession;
use crate::plugin::AccountDecl;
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

/// Which secret of a connection the credential store keeps: its sign-in's
/// tokens, or the value of one of a local server's environment variables.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ConnectionSecret {
    /// The OAuth tokens, as the connector keeps them.
    OAuth,
    /// One piece of a sign-in too long for the store to hold in one value
    /// (ADR-0238), the pieces told apart by the writing they belong to.
    OAuthPart {
        /// Which of the two writings, 0 or 1.
        generation: u8,
        /// Its place in the value, from 0.
        index: u16,
    },
    /// The value of one environment variable of a local connection.
    Environment(ConnectionEnvName),
}

/// Where a connection's secrets are kept: the system credential store, never
/// a file nor a log. The value is read back as it was given. Implemented by
/// `jarvis-storage`.
///
/// Blocking: the credential store may wait on the system. An async caller
/// runs it on a blocking thread.
pub trait ConnectionVault: Send + Sync {
    /// The value kept for `id` and `secret`, `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the credential store cannot be read.
    fn load(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
    ) -> Result<Option<String>, StoreError>;

    /// Keeps `value` for `id` and `secret`, replacing the previous one.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the credential store refuses it.
    fn save(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
        value: &str,
    ) -> Result<(), StoreError>;

    /// Forgets the value kept for `id` and `secret`; forgetting none does
    /// nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the credential store refuses it.
    fn clear(&self, id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError>;
}

/// Asks the user to confirm a local program before it is recorded: the shell
/// shows its exact command in a native dialog. A refusal, or a host with no
/// dialog, records nothing.
#[async_trait]
pub trait ConnectionConsent: Send + Sync {
    /// Whether the user allowed `command` with `args`, shown whole.
    async fn confirm_local(&self, command: &ConnectionCommand, args: &[ConnectionArgument])
    -> bool;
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
    /// any, completes MCP's initialisation and lists its tools. Opens no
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
    /// not complete the initialisation or the tool list.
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

    /// The source of the line under the clock that this connector
    /// declares for `connection`, when it declares one. A connection has
    /// no manifest: its connector says whether its server offers a line.
    fn home_line(&self, _connection: &Connection) -> bool {
        false
    }

    /// Forgets the sign-in tokens kept for `connection` (signed out). A
    /// local connection keeps its environment values until it is removed.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] with
    /// [`ConnectionFailure::VaultUnavailable`] when the credential store
    /// refuses.
    async fn forget(&self, connection: &Connection) -> Result<(), ConnectError>;
}

/// Signs a plugin in to its declared account, keeps the long token in the
/// vault and lends a short one. Implemented by `jarvis-plugins`.
#[async_trait]
pub trait AccountConnector: Send + Sync {
    /// Whether a kept grant covers every scope of `account`.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] when the credential store cannot be read.
    async fn linked(
        &self,
        plugin_id: &PluginId,
        account: &AccountDecl,
    ) -> Result<bool, ConnectError>;

    /// Signs in to `account`: opens its authorization page in the browser,
    /// keeps the long token in the vault, and cancels with `cancel`.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] when the sign-in is refused, cannot start,
    /// gives no long token or is left unanswered too long.
    async fn authorize(
        &self,
        plugin_id: &PluginId,
        account: &AccountDecl,
        lang: Lang,
        cancel: &CancellationToken,
    ) -> Result<(), ConnectError>;

    /// A short access token for `account`, `None` when it is not linked or
    /// its grant does not cover every scope the manifest asks. A linked
    /// account whose refresh fails is given with no token.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] when the kept grant cannot be read; its
    /// detail never holds a token.
    async fn token(
        &self,
        plugin_id: &PluginId,
        account: &AccountDecl,
    ) -> Result<Option<AccountToken>, ConnectError>;

    /// Forgets the long token of `account` and its cached short token at
    /// once.
    ///
    /// # Errors
    ///
    /// [`ConnectError::Failed`] with
    /// [`ConnectionFailure::VaultUnavailable`] when the credential store
    /// refuses.
    async fn forget(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
    ) -> Result<(), ConnectError>;
}
