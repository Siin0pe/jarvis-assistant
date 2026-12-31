//! A connection as it is recorded, where it stands, and what its server
//! publishes about its sign-in.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use super::address::{
    ConnectionArgument, ConnectionCommand, ConnectionEnvName, ConnectionText, ConnectionUrl,
    validate_local,
};
use crate::ids::{ConnectionId, PluginId};
use crate::plugin::access::ToolEffect;
use crate::tool::Localized;

/// A connection the user added (`connection.add`, `connection.add_local`),
/// as `config.toml` records it. Its tokens and environment values are never
/// here: they are in the system credential store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum Connection {
    /// An MCP server online, reached by its address (ADR-0102).
    Online {
        /// Its id, drawn by the core.
        id: ConnectionId,
        /// Its name, as the user knows it (« Google Agenda »).
        name: ConnectionText,
        /// The address of its MCP endpoint.
        url: ConnectionUrl,
        /// Who publishes the server (« Google »), when known.
        publisher: Option<ConnectionText>,
    },
    /// A local MCP server on the computer, started over stdio (ADR-0181).
    Local {
        /// Its id, drawn by the core.
        id: ConnectionId,
        /// Its name, as the user knows it.
        name: ConnectionText,
        /// The program to run, looked up in `PATH` or given as a path.
        command: ConnectionCommand,
        /// The arguments given to the program.
        args: Vec<ConnectionArgument>,
        /// The names of its environment variables; their values are in the
        /// credential store.
        env: Vec<ConnectionEnvName>,
    },
}

/// The same shape, read before the local fields are checked together.
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum RawConnection {
    Online {
        id: ConnectionId,
        name: ConnectionText,
        url: ConnectionUrl,
        publisher: Option<ConnectionText>,
    },
    Local {
        id: ConnectionId,
        name: ConnectionText,
        command: ConnectionCommand,
        args: Vec<ConnectionArgument>,
        env: Vec<ConnectionEnvName>,
    },
}

impl<'de> Deserialize<'de> for Connection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match RawConnection::deserialize(deserializer)? {
            RawConnection::Online {
                id,
                name,
                url,
                publisher,
            } => Ok(Self::Online {
                id,
                name,
                url,
                publisher,
            }),
            RawConnection::Local {
                id,
                name,
                command,
                args,
                env,
            } => Self::local(id, name, command, args, env).map_err(serde::de::Error::custom),
        }
    }
}

impl Connection {
    /// A local connection, its program, arguments and variable names checked
    /// together.
    ///
    /// # Errors
    ///
    /// A [`ConnectionInputError`](super::ConnectionInputError) saying what
    /// does not fit.
    pub fn local(
        id: ConnectionId,
        name: ConnectionText,
        command: ConnectionCommand,
        args: Vec<ConnectionArgument>,
        env: Vec<ConnectionEnvName>,
    ) -> Result<Self, super::ConnectionInputError> {
        validate_local(&command, &args, &env)?;
        Ok(Self::Local {
            id,
            name,
            command,
            args,
            env,
        })
    }

    /// Its id.
    #[must_use]
    pub fn id(&self) -> &ConnectionId {
        match self {
            Self::Online { id, .. } | Self::Local { id, .. } => id,
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &ConnectionText {
        match self {
            Self::Online { name, .. } | Self::Local { name, .. } => name,
        }
    }

    /// Its address, for an online connection.
    #[must_use]
    pub fn url(&self) -> Option<&ConnectionUrl> {
        match self {
            Self::Online { url, .. } => Some(url),
            Self::Local { .. } => None,
        }
    }

    /// Who publishes it, for an online connection when known.
    #[must_use]
    pub fn publisher(&self) -> Option<&ConnectionText> {
        match self {
            Self::Online { publisher, .. } => publisher.as_ref(),
            Self::Local { .. } => None,
        }
    }

    /// Whether it is a local program rather than a server online.
    #[must_use]
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local { .. })
    }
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
    /// What the tool does, in neutral terms: the permission gate's effect
    /// for its calls, and the tool's default permission in « Fonctions »
    /// (ADR-0084).
    pub effect: ToolEffect,
    /// The request the full screen offers at rest for this tool, from the
    /// catalogue's entry of its server (ADR-0167); none for a server outside
    /// the catalogue.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub suggestion: Option<Localized>,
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
    /// The program of a local connection was not found in `PATH` nor at the
    /// path given.
    CommandNotFound,
    /// Windows refuses one of the arguments of a local connection's `.cmd`
    /// or `.bat` script.
    ArgumentRefused,
    /// A work or school account whose organization has not approved Jarvis:
    /// only an administrator can (Microsoft 365).
    AdminApprovalNeeded,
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
    /// The source of the line under the clock that this connection's
    /// connector declares, when it declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub home: Option<PluginId>,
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
