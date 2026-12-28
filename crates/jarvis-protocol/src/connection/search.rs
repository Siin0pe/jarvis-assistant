//! The search for a service's MCP server (ADR-0140): the public registry
//! port ([`ServerRegistry`]), what it lists, and what `connection.search`
//! answers.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::address::{ConnectionText, ConnectionUrl};

/// Reads a public registry of MCP servers. Implemented by `jarvis-plugins`.
#[async_trait]
pub trait ServerRegistry: Send + Sync {
    /// The latest version of the servers whose registry name contains
    /// `name`, in the registry's order. Nothing but `name` is sent.
    ///
    /// Cancel safe. Bounded in time and in the size read.
    ///
    /// # Errors
    ///
    /// [`RegistryError`] when the registry gives no readable list; a list
    /// with no server is not an error.
    async fn search(&self, name: &str) -> Result<Vec<RegistryEntry>, RegistryError>;
}

/// The registry gave no readable list. `detail` is for the log: it never
/// quotes what the registry sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the registry cannot be read: {detail}")]
pub struct RegistryError {
    /// What went wrong, for the log.
    pub detail: String,
}

/// One server as the registry lists it: text from outside, unchecked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    /// Its name, `namespace/name`; the registry checks who owns the
    /// namespace.
    pub name: String,
    /// Its title, when it has one.
    pub title: Option<String>,
    /// Whether the registry says its status is `active`.
    pub active: bool,
    /// The addresses it is served at.
    pub remotes: Vec<RegistryRemote>,
}

/// One address a registry entry is served at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryRemote {
    /// Whether its transport is Streamable HTTP.
    pub streamable_http: bool,
    /// The address as written, which may hold `{variables}`.
    pub url: String,
    /// Whether a request must carry a header the user would provide.
    pub needs_header: bool,
}

/// Where a server found comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ServerOrigin {
    /// Jarvis's own catalogue (ADR-0104).
    Catalogue,
    /// The public registry of MCP servers.
    Registry,
}

/// A server found for a service. It holds nothing its publisher wrote but
/// its address and the domain that publishes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct FoundServer {
    /// The address of its MCP endpoint.
    pub url: ConnectionUrl,
    /// The domain that publishes it: the registry's namespace read back as
    /// a domain (`com.notion` is `notion.com`), the host for the catalogue.
    pub publisher: String,
    /// Where it was found.
    pub origin: ServerOrigin,
    /// Whether Jarvis's own list says this domain is the service's. Any
    /// other server may be anyone's.
    pub official: bool,
}

/// What the card of a `connections.add` shows when a search of this turn
/// found its server: the service asked for and the server found, never
/// what the model wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ConnectionCard {
    /// The service the search was asked for.
    pub service: ConnectionText,
    /// The server found.
    pub server: FoundServer,
}

/// What a search for a service ends with (`connection.search`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "result",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ConnectionSearch {
    /// Servers that answered in MCP, at most three: the official ones
    /// alone, else others.
    Found {
        /// The servers, never empty.
        servers: Vec<FoundServer>,
    },
    /// No server to give: none of the registry's passed the checks, the
    /// name is too short for it, or the catalogue's server is one this
    /// build cannot sign in to.
    NotFound,
    /// The registry could not be read: nothing is known of the service.
    RegistryUnreachable,
    /// The search was stopped (`connection.search_cancel`).
    Cancelled,
}
