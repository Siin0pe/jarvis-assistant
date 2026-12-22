//! A connection as it is recorded, where it stands, and what its server
//! publishes about its sign-in.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::address::{ConnectionText, ConnectionUrl};
use crate::ids::ConnectionId;
use crate::verdict::PermissionReason;

/// A connection the user added (`connection.add`), as `config.toml`
/// records it. Its tokens are never here: they are in the system credential
/// store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Connection {
    /// Its id, drawn by the core.
    pub id: ConnectionId,
    /// Its name, as the user knows it (« Google Agenda »).
    pub name: ConnectionText,
    /// The address of its MCP endpoint.
    pub url: ConnectionUrl,
    /// Who publishes the server (« Google »), when known.
    pub publisher: Option<ConnectionText>,
}

/// One tool a connected server listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConnectionTool {
    /// The tool's name, as the server lists it: the permission rules of
    /// `permissions.toml` name it.
    pub name: String,
    /// What the server says it does: text from outside.
    pub description: String,
    /// Why a call asks, as the permission gate holds it: the tool's
    /// default permission in « Fonctions » (ADR-0084).
    pub confirm: Option<PermissionReason>,
}

/// Why a connection could not be made, or stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConnectionFailure {
    /// The server could not be reached: no network, a name that does not
    /// resolve, a refused connection, an error status.
    Unreachable,
    /// The server answered, but not as an MCP server.
    NotMcp,
    /// The sign-in failed: refused in the browser, or the authorization
    /// server refused Jarvis or its code.
    AuthorizationRefused,
    /// The sign-in page was left without an answer for too long.
    AuthorizationTimedOut,
    /// The server asks for a sign-in Jarvis cannot do: no authorization
    /// server metadata, no way to register Jarvis as a client.
    AuthorizationUnsupported,
    /// The server only knows clients registered by hand, and this build of
    /// Jarvis was made without its own (ADR-0121).
    ClientMissing,
    /// The browser could not be opened on the sign-in page.
    BrowserUnavailable,
    /// The system credential store cannot keep or give the tokens.
    VaultUnavailable,
    /// A tool of the server has the name of a tool already offered by a
    /// plugin or another connection.
    ToolTaken,
    /// The server took too long to answer its initialization or its tool
    /// list.
    TimedOut,
    /// A connected server closed the connection.
    Lost,
}

/// Where a connection stands, published with `connection.state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ConnectionState {
    /// Not connected: just added, signed out, or not signed in yet.
    Disconnected,
    /// The sign-in page is open in the browser; Jarvis waits for its answer.
    Authorizing,
    /// Jarvis reaches the server, initializes MCP and reads its tools.
    Connecting,
    /// Connected: its tools are the model's, through the permission gate.
    Connected {
        /// The tools the server listed, in its order.
        tools: Vec<ConnectionTool>,
    },
    /// The last attempt failed, or the connection was lost.
    Failed {
        /// Why.
        failure: ConnectionFailure,
    },
}

/// A connection and where it stands, for `connection.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConnectionInfo {
    /// The connection.
    pub connection: Connection,
    /// Where it stands.
    pub state: ConnectionState,
}

/// How Jarvis would register itself with an authorization server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ClientRegistration {
    /// With Jarvis's Client ID Metadata Document: the server reads it at
    /// its HTTPS address, no registration is kept.
    MetadataDocument,
    /// With Dynamic Client Registration (RFC 7591): the server gives Jarvis
    /// a client id.
    Dynamic,
    /// With the client Jarvis's maintainers registered once with the
    /// server's publisher (ADR-0121).
    Registered,
    /// The server offers neither: Jarvis cannot sign in.
    Unsupported,
}

/// How a server's sign-in works, read from its protected resource metadata
/// (RFC 9728) and its authorization server's metadata (RFC 8414).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConnectionAuthorization {
    /// The authorization server, by its issuer, when it names one.
    pub issuer: Option<String>,
    /// The scopes it offers, when it lists them.
    pub scopes: Vec<String>,
    /// How Jarvis would register.
    pub registration: ClientRegistration,
}

/// What a server publishes about itself before any sign-in, for
/// `connection.inspect`: the card that proposes a connection shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConnectionMetadata {
    /// The address read.
    pub url: ConnectionUrl,
    /// How its sign-in works; `None` when it publishes no authorization:
    /// the server is then reached without a sign-in.
    pub authorization: Option<ConnectionAuthorization>,
}
