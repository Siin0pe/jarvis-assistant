//! The connections to MCP servers online (ADR-0102): their records read
//! from `config.toml`, their servers reached by `jarvis-plugins`'
//! [`HttpConnector`], their tokens in the system credential store, their
//! sign-in pages opened in the default browser.

use std::sync::Arc;

use jarvis_core::{ConnectionHost, EventBus, PermissionGate, ServerSearch};
use jarvis_plugins::{HttpConnector, McpRegistry, SystemBrowser, google_servers};
use jarvis_protocol::{Connection, ConnectionStore, ConnectionVault, McpConnector, ServerHost};
use jarvis_storage::{Config, ConfigStore};

/// The connections `config` records.
pub(super) fn recorded(config: &Config) -> Vec<Connection> {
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
) -> (ConnectionHost, Arc<ServerSearch>) {
    let connector: Arc<dyn McpConnector> = Arc::new(
        HttpConnector::new(
            Arc::clone(store) as Arc<dyn ConnectionVault>,
            Arc::new(SystemBrowser),
        )
        .with_registered(google_servers()),
    );
    let search = Arc::new(ServerSearch::new(
        Arc::clone(&connector),
        Arc::new(McpRegistry::default()),
    ));
    let host = ConnectionHost::new(
        connector,
        servers,
        Arc::clone(store) as Arc<dyn ConnectionStore>,
        bus.clone(),
        recorded,
    )
    .with_permissions(permissions);
    (host, search)
}
