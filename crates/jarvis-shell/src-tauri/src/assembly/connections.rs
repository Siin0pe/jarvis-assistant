//! The connections to MCP servers online (ADR-0102): their records read
//! from `config.toml`, their servers reached by `jarvis-plugins`'
//! [`HttpConnector`], their tokens in the system credential store, their
//! sign-in pages opened in the default browser.

use std::sync::Arc;

use jarvis_core::{ConnectionHost, EventBus, PermissionGate, ServerSearch};
use jarvis_plugins::{
    HttpConnector, McpRegistry, SystemBrowser, google_servers, known_services, microsoft_client,
};
use jarvis_protocol::{
    Connection, ConnectionConsent, ConnectionInputError, ConnectionStore, ConnectionVault,
    McpConnector, ServerHost,
};
use jarvis_storage::{Config, ConfigStore};

/// The connections `config` records.
///
/// # Errors
///
/// [`ConnectionInputError`] when a local connection's program and arguments
/// do not fit together.
pub(super) fn recorded(config: &Config) -> Result<Vec<Connection>, ConnectionInputError> {
    config
        .connections
        .iter()
        .map(|(id, saved)| saved.clone().into_connection(id.clone()))
        .collect()
}

/// The host of the `recorded` connections, their tools given to `servers`,
/// and the search for a service's server, which reaches them the same way.
pub(super) fn connection_host(
    servers: Arc<dyn ServerHost>,
    store: &Arc<ConfigStore>,
    bus: &EventBus,
    permissions: PermissionGate,
    recorded: Vec<Connection>,
    consent: Arc<dyn ConnectionConsent>,
) -> (ConnectionHost, Arc<ServerSearch>) {
    let vault = Arc::clone(store) as Arc<dyn ConnectionVault>;
    let connector: Arc<dyn McpConnector> = Arc::new(
        HttpConnector::new(Arc::clone(&vault), Arc::new(SystemBrowser))
            .with_registered(google_servers())
            .with_microsoft(microsoft_client()),
    );
    let known = Arc::new(known_services());
    let search = Arc::new(ServerSearch::new(
        Arc::clone(&connector),
        Arc::new(McpRegistry::default()),
        Arc::clone(&known),
    ));
    let host = ConnectionHost::new(
        connector,
        servers,
        Arc::clone(store) as Arc<dyn ConnectionStore>,
        bus.clone(),
        recorded,
        known,
    )
    .with_permissions(permissions)
    .with_vault(vault)
    .with_consent(consent);
    (host, search)
}
