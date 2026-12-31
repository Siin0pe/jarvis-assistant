//! The core tools that find and add a connection (ADR-0105, ADR-0140,
//! ADR-0178). `connections.find` searches the catalogue and the MCP registry
//! for a service's server and gives the model only its service, address,
//! publisher and whether it is official. `connections.add` takes the
//! address of an MCP server online the user gave or a search of the turn
//! found; the connection is named after the address's host. The gate asks
//! it on a card whatever the tool's permission, with no « toujours », and
//! only the card's button answers it: a spoken « oui » does not. The card
//! names the service, its address, where it was found, whether it is
//! official and the account, and says what it can reach. Once allowed, the
//! connection host records it and connects it, the sign-in page opening in
//! the browser when its server asks one; the turn waits for the connection
//! and goes on with the request once it is connected.
//!
//! The model gives an address, never a program to run: `ConnectionUrl`
//! takes `https`, or `http` on the loopback only. Its arguments name no
//! permission: a connection's tools are set by the user in « Fonctions ».
//!
//! A leaf: the agent loop and the permission gate name it; the connection
//! host and the search service answer it.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;

use crate::messages;
use async_trait::async_trait;
use jarvis_protocol::{
    AccountAddress, CORE_PLUGIN, CatalogueId, ConnectionCard, ConnectionFailure, ConnectionSearch,
    ConnectionState, ConnectionText, ConnectionUrl, CoreToolName, Decision, FoundServer, Lang,
    ToolCall, ToolSpec, TurnId,
};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

/// Name of the core tool that finds a service's server.
pub(crate) const CONNECTIONS_FIND: &str = CoreToolName::ConnectionsFind.as_str();

/// Name of the core tool that adds a connection.
pub(crate) const CONNECTIONS_ADD: &str = CoreToolName::ConnectionsAdd.as_str();

/// How long the turn waits for a connection added or linked in it: the 10
/// min a sign-in may take in the browser and the two connection attempts
/// around it, 30 s each (`docs/rules/numbers.md`). The connection ends
/// before; this bounds the turn if its task does not.
pub(crate) const LINK_WAIT: Duration = Duration::from_mins(11);

/// The arguments of `connections.find`, parsed strictly: the model's output
/// is untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FindArgs {
    service: String,
}

/// The service identifier `call` asks to find a server for.
///
/// # Errors
///
/// A reason the model can read: no service, one too long, or an unknown
/// field.
pub(crate) fn find_service(call: &ToolCall) -> Result<ConnectionText, String> {
    let FindArgs { service } = FindArgs::deserialize(&call.arguments)
        .map_err(|err| format!("connections.find takes the service's identifier: {err}"))?;
    ConnectionText::new(&service)
        .map_err(|err| format!("connections.find takes a shorter service identifier: {err}"))
}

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
        messages::connection_card(lang, host.as_str())
    }

    /// The card's sentence when a search of the turn found the server:
    /// the service's name alone, the card showing the rest.
    pub(crate) fn card_for(&self, found: Option<&ConnectionCard>, lang: Lang) -> String {
        let Some(card) = found else {
            return self.card(lang);
        };
        messages::connection_add(lang, card.service.as_str())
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
    Some(if done {
        messages::connection_added(lang, host.as_str())
    } else {
        messages::connection_add(lang, host.as_str())
    })
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: CONNECTIONS_ADD.to_owned(),
        description: "Add an MCP server.".to_owned(),
        // No `additionalProperties`: `check` refuses any other argument, and
        // the definition is sent with every request.
        input_schema: json!({
            "type": "object",
            "properties": { "url": { "type": "string" } },
            "required": ["url"],
        }),
    }
}

/// The find tool as the model sees it.
pub(crate) fn find_spec() -> ToolSpec {
    ToolSpec {
        name: CONNECTIONS_FIND.to_owned(),
        description: "Find a service's MCP server to connect it, or when one is missing. \
                      Give the service's identifier."
            .to_owned(),
        input_schema: json!({
            "type": "object",
            "properties": { "service": { "type": "string" } },
            "required": ["service"],
        }),
    }
}

/// Whether `call` is the core's `connections.add`.
pub(crate) fn is_add(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == CONNECTIONS_ADD
}

/// Whether `call` is the core's `connections.find`.
pub(crate) fn is_find(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == CONNECTIONS_FIND
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read, as [`Proposed::read`] or [`find_service`]
/// gives it.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if is_add(call) {
        return Proposed::read(&call.arguments).map(drop);
    }
    if is_find(call) {
        return find_service(call).map(drop);
    }
    Ok(())
}

/// Searches for a service's server: the search service.
#[async_trait]
pub(crate) trait ConnectionFinder: Send + Sync {
    /// The servers of `service`, until `cancel` fires.
    async fn search_service(
        &self,
        service: &ConnectionText,
        cancel: &CancellationToken,
    ) -> ConnectionSearch;

    /// The identifiers of the services a search knows, for an unknown one.
    fn known_service_ids(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Adds and connects a connection the user confirmed, and lists the
/// user's connections and the accounts they can link: the connection host.
#[async_trait]
pub(crate) trait ConnectionControl: Send + Sync {
    /// Records `proposed` and connects it, its sign-in page opening in the
    /// browser when its server asks one; gives its state to follow, or why
    /// not.
    async fn add_proposed(self: Arc<Self>, proposed: Proposed) -> Result<Linking, String>;

    /// The connections the user added, as the prompt names them.
    fn known(&self) -> Vec<KnownConnection>;

    /// The accounts of the catalogue the user can link: those not connected
    /// that this build can sign in to.
    fn linkable(&self) -> Vec<LinkableAccount>;

    /// Records `account`'s connection unless it is already, and starts
    /// connecting it, its sign-in page opening in the browser; says why not
    /// otherwise.
    async fn link(self: Arc<Self>, account: CatalogueId) -> Result<Linking, String>;

    /// What the model reads once `account` is linked, from its service's
    /// description; empty for none.
    fn linked_note(&self, _account: &CatalogueId) -> String {
        String::new()
    }
}

/// An account of the catalogue the user has not linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkableAccount {
    pub(crate) id: CatalogueId,
    /// Its name, as the user knows it (« Gmail »).
    pub(crate) name: ConnectionText,
    /// Whether the user linked it before and it is not connected now.
    pub(crate) recorded: bool,
    /// Whether the service is a mailbox a mail plugin stands in for.
    pub(crate) mailbox: bool,
}

/// A connection being added or linked: its name and its connection's state,
/// as it changes.
#[derive(Debug)]
pub(crate) struct Linking {
    pub(crate) name: ConnectionText,
    pub(crate) state: watch::Receiver<ConnectionState>,
}

/// Whether an added or linked connection has ended: connected or failed.
const fn is_over(state: &ConnectionState) -> bool {
    matches!(
        state,
        ConnectionState::Connected { .. }
            | ConnectionState::Failed { .. }
            | ConnectionState::Disconnected
    )
}

/// A connection added on the user's click, followed by the turn until it is
/// connected or cannot be.
pub(crate) struct Started {
    linking: Linking,
    /// When the turn stops waiting ([`LINK_WAIT`]).
    until: Instant,
}

/// Why a connection is not connected, for the model to tell the user.
pub(crate) const fn why(failure: Option<ConnectionFailure>) -> &'static str {
    match failure {
        None => "the user stopped it in Fonctions",
        Some(ConnectionFailure::AuthorizationRefused) => {
            "the sign-in was refused or not finished in the browser"
        }
        Some(ConnectionFailure::AuthorizationTimedOut) => {
            "the sign-in page was left without an answer"
        }
        Some(ConnectionFailure::AdminApprovalNeeded) => {
            "an administrator of the user's organization has to approve Jarvis first"
        }
        Some(ConnectionFailure::BrowserUnavailable) => "the browser could not be opened",
        Some(ConnectionFailure::VaultUnavailable) => {
            "the system's credential store could not keep the sign-in"
        }
        Some(
            ConnectionFailure::Unreachable | ConnectionFailure::TimedOut | ConnectionFailure::Lost,
        ) => "its server did not answer; the user can check the network and ask again",
        Some(ConnectionFailure::CommandNotFound) => "the program was not found on this computer",
        Some(ConnectionFailure::ArgumentRefused) => {
            "Windows refused one of the program's arguments"
        }
        Some(
            ConnectionFailure::NotMcp
            | ConnectionFailure::AuthorizationUnsupported
            | ConnectionFailure::ClientMissing
            | ConnectionFailure::ToolTaken,
        ) => "Jarvis could not connect to it",
    }
}

impl Started {
    /// Waits until the sign-in page is open, and says so, or until the
    /// attempt ended without one.
    pub(crate) async fn signs_in(&mut self) -> bool {
        let page = self
            .linking
            .state
            .wait_for(|state| *state == ConnectionState::Authorizing || is_over(state));
        let open = tokio::time::timeout_at(self.until, page).await;
        matches!(open, Ok(Ok(state)) if *state == ConnectionState::Authorizing)
    }

    /// What Jarvis shows while the page is open, in `lang`.
    pub(crate) fn awaited(&self, lang: Lang) -> String {
        messages::account_awaited(lang, self.linking.name.as_str())
    }

    /// Waits until the connection is connected or cannot be, and says which.
    ///
    /// # Errors
    ///
    /// A reason the model can read: a sign-in refused or left, or a server
    /// that does not answer.
    pub(crate) async fn ended(self) -> Result<String, String> {
        let Self {
            linking: Linking { name, mut state },
            until,
        } = self;
        let Ok(ended) = tokio::time::timeout_at(until, state.wait_for(is_over)).await else {
            tracing::warn!("the connection did not end in time");
            return Err(format!(
                "{name} is not connected yet: its sign-in did not end"
            ));
        };
        match ended.as_deref() {
            Ok(ConnectionState::Connected { .. }) => Ok(format!(
                "The {name} connection is added and connected. Its tools are available. Go on \
                 with the user's request now; when they are not offered yet, load them first \
                 with tools.load."
            )),
            Ok(ConnectionState::Failed { failure }) => Err(format!(
                "The {name} connection is added but not connected: {}",
                why(Some(*failure))
            )),
            Ok(_) | Err(_) => Err(format!(
                "The {name} connection is added but not connected: {}",
                why(None)
            )),
        }
    }
}

/// A connection as the system prompt names it, so the model never claims
/// one the user does not have (JAR-447).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownConnection {
    /// Its name, as the user knows it (« Gmail »).
    pub(crate) name: ConnectionText,
    /// Whether its tools are the model's now.
    pub(crate) connected: bool,
    /// Its account's address, when the server's provider gives it.
    pub(crate) account: Option<AccountAddress>,
}

/// Gives the agent loop the connection host and the search service, made
/// after it, and keeps the servers found in each turn for its guard and
/// its card. Weak, so neither keeps the other alive.
#[derive(Clone, Default)]
pub struct ConnectionLink {
    control: Arc<OnceLock<Weak<dyn ConnectionControl>>>,
    finder: Arc<OnceLock<Weak<dyn ConnectionFinder>>>,
    found: Arc<Mutex<HashMap<TurnId, Vec<ConnectionCard>>>>,
}

impl std::fmt::Debug for ConnectionLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionLink")
            .field("offered", &self.offers_tool())
            .field("offered_find", &self.offers_find())
            .finish()
    }
}

impl ConnectionLink {
    /// Binds the link, once: a second binding is ignored.
    pub(crate) fn bind(&self, control: Weak<dyn ConnectionControl>) {
        if self.control.set(control).is_err() {
            tracing::warn!("connections.add is already answered");
        }
    }

    /// Binds the search, once: a second binding is ignored.
    pub(crate) fn bind_finder(&self, finder: Weak<dyn ConnectionFinder>) {
        if self.finder.set(finder).is_err() {
            tracing::warn!("connections.find is already answered");
        }
    }

    pub(crate) fn control(&self) -> Option<Arc<dyn ConnectionControl>> {
        self.control.get().and_then(Weak::upgrade)
    }

    pub(crate) fn finder(&self) -> Option<Arc<dyn ConnectionFinder>> {
        self.finder.get().and_then(Weak::upgrade)
    }

    /// Whether the model is offered `connections.add`: something answers it.
    pub(crate) fn offers_tool(&self) -> bool {
        self.control().is_some()
    }

    /// Whether the model is offered `connections.find`: something searches.
    pub(crate) fn offers_find(&self) -> bool {
        self.finder().is_some()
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

    /// The servers a search of `turn_id` found, with the service searched.
    pub(crate) fn found(&self, turn_id: &TurnId) -> Vec<ConnectionCard> {
        self.found.lock().get(turn_id).cloned().unwrap_or_default()
    }

    /// Forgets the servers found in `turn_id`, once its request ends.
    pub(crate) fn forget_found(&self, turn_id: &TurnId) {
        self.found.lock().remove(turn_id);
    }

    /// Keeps the servers `servers` for `turn_id`, with the service searched.
    fn remember_found(&self, turn_id: &TurnId, service: &ConnectionText, servers: &[FoundServer]) {
        let mut found = self.found.lock();
        let cards = found.entry(turn_id.clone()).or_default();
        for server in servers {
            if !cards.iter().any(|card| card.server.url == server.url) {
                cards.push(ConnectionCard {
                    service: service.clone(),
                    server: server.clone(),
                });
            }
        }
    }
}

/// Starts an allowed `connections.add` through `link`: it runs only when the
/// gate asked it on a card and the user allowed it. The connection starts in
/// a task of its own: a turn cancelled meanwhile never leaves it half
/// recorded, and a sign-in under way goes on without the turn.
///
/// # Errors
///
/// A reason the model can read: arguments that cannot be read, a call the
/// user did not confirm, an address already added, or nothing answers the
/// tool.
pub(crate) async fn start(link: &ConnectionLink, call: &ToolCall) -> Result<Started, String> {
    let proposed = Proposed::read(&call.arguments)?;
    if call.decision != Some(Decision::Ask) {
        return Err("a connection is added only once the user confirms it on its card".to_owned());
    }
    let control = link.control().ok_or("the connections cannot be reached")?;
    let linking = tokio::spawn(control.add_proposed(proposed).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "adding a connection stopped");
            "the connection could not be added".to_owned()
        })??;
    Ok(Started {
        linking,
        until: Instant::now() + LINK_WAIT,
    })
}

/// Runs `connections.find` for `turn_id`: searches, keeps the servers found
/// for the turn's guard and card, and says what the model may tell.
///
/// # Errors
///
/// A reason the model can read: arguments that cannot be read, or nothing
/// answers the search.
pub(crate) async fn run_find(
    link: &ConnectionLink,
    turn_id: &TurnId,
    call: &ToolCall,
    cancel: &CancellationToken,
) -> Result<String, String> {
    let service = find_service(call)?;
    let finder = link.finder().ok_or("the connections cannot be searched")?;
    let result = finder.search_service(&service, cancel).await;
    if let ConnectionSearch::Found { servers } = &result {
        link.remember_found(turn_id, &service, servers);
    }
    Ok(found_text(&service, &result, &finder.known_service_ids()))
}

/// What the model reads of `result` for `service`: only the service, each
/// server's address, publisher and whether it is official, never what its
/// publisher wrote; an unknown service is given the identifiers Jarvis knows.
fn found_text(service: &ConnectionText, result: &ConnectionSearch, ids: &[String]) -> String {
    match result {
        ConnectionSearch::Found { servers } => {
            let multiple = servers.len() > 1;
            let heading = if multiple {
                format!("Servers found for {service} (ask the user which one they want):")
            } else {
                format!("One server found for {service}:")
            };
            let mut text = heading;
            for server in servers {
                text.push_str("\n- service: ");
                text.push_str(service.as_str());
                text.push_str("; url: ");
                text.push_str(server.url.as_str());
                text.push_str("; publisher: ");
                text.push_str(&server.publisher);
                text.push_str("; official: ");
                text.push_str(if server.official { "yes" } else { "no" });
            }
            text.push_str(if multiple {
                "\nThen call connections.add with the chosen url; the user confirms on a card."
            } else {
                "\nCall connections.add with its url; the user confirms on a card."
            });
            text
        }
        // No second search follows: this result counts as text from outside.
        ConnectionSearch::NotFound if !ids.is_empty() => format!(
            "No reliable server was found for {service}. Known services: {}. Tell the user so: \
             name the one they may mean, or ask them for the server's address.",
            ids.join(", ")
        ),
        ConnectionSearch::NotFound => format!(
            "No reliable server was found for {service}. Tell the user so, and ask them for the \
             server's address."
        ),
        ConnectionSearch::RegistryUnreachable => format!(
            "The MCP registry could not be read, so no server was found for {service}. Tell the \
             user so, and ask them for the server's address."
        ),
        ConnectionSearch::Cancelled => format!("The search for {service} was cancelled."),
    }
}

#[cfg(test)]
mod tests;
