//! The core tool that adds a connection (ADR-0105). `connections.add`
//! takes the address of an MCP server online the user gave; the
//! connection is named after the address's host. The gate asks it on a
//! card whatever the tool's permission, with no « toujours », and only the
//! card's button answers it: a spoken « oui » does not. The card names the
//! host that serves it and its address, and says what it can reach. Once allowed, the connection
//! host records it and connects it, the sign-in page opening in the
//! browser when its server asks one.
//!
//! The model gives an address, never a program to run: `ConnectionUrl`
//! takes `https`, or `http` on the loopback only. Its arguments name no
//! permission: a connection's tools are set by the user in « Fonctions ».
//!
//! A leaf: the agent loop and the permission gate name it; the connection
//! host answers it.

use std::sync::{Arc, OnceLock, Weak};

use async_trait::async_trait;
use jarvis_protocol::{
    CORE_PLUGIN, CatalogueId, ConnectionState, ConnectionText, ConnectionUrl, CoreToolName,
    Decision, Lang, ToolCall, ToolSpec,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tracing::Instrument;

/// Name of the core tool that adds a connection.
pub(crate) const CONNECTIONS_ADD: &str = CoreToolName::ConnectionsAdd.as_str();

/// The arguments of `connections.add`, parsed strictly: the model's output
/// is untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddArgs {
    /// The address of the server's MCP endpoint.
    url: String,
}

/// A connection the model proposes, read from its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Proposed {
    /// The name the settings show: the address's host.
    pub(crate) name: ConnectionText,
    /// The address of the server.
    pub(crate) url: ConnectionUrl,
}

impl Proposed {
    /// The connection `arguments` propose.
    ///
    /// # Errors
    ///
    /// A reason the model can read: a field missing or unknown, an address
    /// that is no MCP server online, a host too long to name it.
    pub(crate) fn read(arguments: &Value) -> Result<Self, String> {
        let AddArgs { url } = AddArgs::deserialize(arguments)
            .map_err(|err| format!("connections.add takes the server's url: {err}"))?;
        let url = ConnectionUrl::parse(&url).map_err(|err| {
            format!("connections.add takes the address of an MCP server online: {err}")
        })?;
        let name = ConnectionText::new(&url.host())
            .map_err(|err| format!("connections.add takes a shorter host: {err}"))?;
        Ok(Self { name, url })
    }

    /// The card's sentence, in `lang`: the host that serves the
    /// connection, and what it can reach. The address itself is the card's
    /// value.
    pub(crate) fn card(&self, lang: Lang) -> String {
        let host = &self.name;
        match lang {
            Lang::Fr => format!(
                "Ajouter la connexion {host}. Elle pourra lire et modifier ce à quoi ton compte \
                 lui donne accès."
            ),
            Lang::En => format!(
                "Add the {host} connection. It can read and change what your account gives it \
                 access to."
            ),
        }
    }
}

/// What the user is told of `call`, a `connections.add`: the connection
/// added when it is `done`, else the step that was not. `None` for any other
/// call, and for an address no connection has.
pub(crate) fn receipt(call: &ToolCall, done: bool, lang: Lang) -> Option<String> {
    if call.plugin_id.as_str() != CORE_PLUGIN || call.tool != CONNECTIONS_ADD {
        return None;
    }
    let host = Proposed::read(&call.arguments).ok()?.name;
    Some(match (done, lang) {
        (true, Lang::Fr) => format!("Connexion ajoutée : {host}"),
        (true, Lang::En) => format!("Connection added: {host}"),
        (false, Lang::Fr) => format!("Ajouter la connexion {host}"),
        (false, Lang::En) => format!("Add the {host} connection"),
    })
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: CONNECTIONS_ADD.to_owned(),
        description: "Add the MCP server at the https address the user gave.".to_owned(),
        // No `additionalProperties`: `check` refuses any other argument, and
        // the definition is sent with every request.
        input_schema: json!({
            "type": "object",
            "properties": { "url": { "type": "string" } },
            "required": ["url"],
        }),
    }
}

/// Whether `call` is the core's `connections.add`.
pub(crate) fn is_add(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == CONNECTIONS_ADD
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read, as [`Proposed::read`] gives it.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if !is_add(call) {
        return Ok(());
    }
    Proposed::read(&call.arguments).map(drop)
}

/// Adds and connects a connection the user confirmed: the connection host.
#[async_trait]
pub(crate) trait ConnectionControl: Send + Sync {
    /// Records `proposed` and connects it; says what the model may tell,
    /// or why not.
    async fn add_proposed(self: Arc<Self>, proposed: Proposed) -> Result<String, String>;

    /// The connections the user added, as the prompt names them.
    fn known(&self) -> Vec<KnownConnection>;

    /// The accounts of the catalogue the user can link: those not connected
    /// that this build can sign in to.
    fn linkable(&self) -> Vec<LinkableAccount>;

    /// Records `account`'s connection unless it is already, and starts
    /// connecting it, its sign-in page opening in the browser; says why not
    /// otherwise.
    async fn link(self: Arc<Self>, account: CatalogueId) -> Result<Linking, String>;
}

/// An account of the catalogue the user has not linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkableAccount {
    pub(crate) id: CatalogueId,
    /// Its name, as the user knows it (« Gmail »).
    pub(crate) name: ConnectionText,
    /// Whether the user linked it before and it is not connected now.
    pub(crate) recorded: bool,
}

/// An account being linked: its connection's state, as it changes.
#[derive(Debug)]
pub(crate) struct Linking {
    pub(crate) name: ConnectionText,
    pub(crate) state: watch::Receiver<ConnectionState>,
}

/// A connection as the system prompt names it, so the model never claims
/// one the user does not have (JAR-447).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownConnection {
    /// Its name, as the user knows it (« Gmail »).
    pub(crate) name: ConnectionText,
    /// Whether its tools are the model's now.
    pub(crate) connected: bool,
}

/// Gives the agent loop the connection host, made after it. Weak, so
/// neither keeps the other alive.
#[derive(Clone, Default)]
pub struct ConnectionLink(Arc<OnceLock<Weak<dyn ConnectionControl>>>);

impl std::fmt::Debug for ConnectionLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionLink")
            .field("offered", &self.offers_tool())
            .finish()
    }
}

impl ConnectionLink {
    /// Binds the link, once: a second binding is ignored.
    pub(crate) fn bind(&self, control: Weak<dyn ConnectionControl>) {
        if self.0.set(control).is_err() {
            tracing::warn!("connections.add is already answered");
        }
    }

    pub(crate) fn control(&self) -> Option<Arc<dyn ConnectionControl>> {
        self.0.get().and_then(Weak::upgrade)
    }

    /// Whether the model is offered the tool: something answers it.
    pub(crate) fn offers_tool(&self) -> bool {
        self.control().is_some()
    }

    /// The connections the user added; none while nothing answers the link.
    pub(crate) fn known(&self) -> Vec<KnownConnection> {
        self.control()
            .map_or_else(Vec::new, |control| control.known())
    }

    /// The accounts the user can link; none while nothing answers the link.
    pub(crate) fn linkable(&self) -> Vec<LinkableAccount> {
        self.control()
            .map_or_else(Vec::new, |control| control.linkable())
    }
}

/// Runs an allowed `connections.add` through `link`, in a task of its own:
/// a turn cancelled meanwhile never leaves a connection half recorded. It
/// runs only when the gate asked it on a card and the user allowed it.
///
/// # Errors
///
/// A reason the model can read: arguments that cannot be read, a call the
/// user did not confirm, an address already added, or nothing answers the
/// tool.
pub(crate) async fn run(link: &ConnectionLink, call: &ToolCall) -> Result<String, String> {
    let proposed = Proposed::read(&call.arguments)?;
    if call.decision != Some(Decision::Ask) {
        return Err("a connection is added only once the user confirms it on its card".to_owned());
    }
    let control = link.control().ok_or("the connections cannot be reached")?;
    tokio::spawn(control.add_proposed(proposed).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "adding a connection stopped");
            "the connection could not be added".to_owned()
        })?
}

#[cfg(test)]
mod tests;
