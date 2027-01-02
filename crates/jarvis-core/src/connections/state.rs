//! What the connection host and its tasks share: each connection's entry
//! and run, under the host's lock. A leaf the host, its run task and the
//! proposed connections import.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use jarvis_protocol::{
    AccountAddress, AccountConnector, AccountDecl, AccountState, CommandError, Connection,
    ConnectionConsent, ConnectionEnvName, ConnectionId, ConnectionSecret, ConnectionState,
    ConnectionStore, ConnectionVault, Event, KnownServices, McpConnector, PluginId, ServerHost,
    StoreError,
};
use parking_lot::Mutex;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;
use crate::permissions::PermissionGate;

/// One connection and what runs for it.
pub(super) struct Entry {
    pub(super) connection: Connection,
    /// Watched by who waits for it to connect (`linked`).
    pub(super) state: watch::Sender<ConnectionState>,
    pub(super) run: Option<Run>,
    /// The tools seen on this connection, kept after a disconnect or a
    /// failure so removing it forgets their rules (ADR-0239).
    pub(super) tools: Vec<String>,
    /// The account's address, since its server last connected.
    pub(super) account: Option<AccountAddress>,
}

impl Entry {
    /// `connection`, neither connected nor connecting.
    pub(super) fn disconnected(connection: Connection) -> Self {
        Self {
            connection,
            state: watch::Sender::new(ConnectionState::Disconnected),
            run: None,
            tools: Vec::new(),
            account: None,
        }
    }

    /// Whether its server's tools are the model's now.
    pub(super) fn is_connected(&self) -> bool {
        matches!(*self.state.borrow(), ConnectionState::Connected { .. })
    }
}

/// The task that connects a connection and watches its server.
pub(super) struct Run {
    pub(super) cancel: CancellationToken,
    pub(super) task: JoinHandle<()>,
}

/// One account a plugin declares, its state and its sign-in under way.
pub(super) struct AccountEntry {
    pub(super) plugin_id: PluginId,
    pub(super) decl: AccountDecl,
    pub(super) state: AccountState,
    /// No token is lent while an unlink has not finished, nor after one that
    /// could not clear the vault until a sign-in succeeds.
    pub(super) blocked: bool,
    /// An unlink is under way: no sign-in may start or mark the account
    /// linked until it ends.
    pub(super) unlinking: bool,
    pub(super) run: Option<(CancellationToken, JoinHandle<()>)>,
}

impl AccountEntry {
    pub(super) fn new(plugin_id: PluginId, decl: AccountDecl) -> Self {
        Self {
            plugin_id,
            decl,
            state: AccountState::Unlinked,
            blocked: false,
            unlinking: false,
            run: None,
        }
    }
}

/// What the host and its tasks share.
pub(crate) struct Inner {
    pub(super) connector: Arc<dyn McpConnector>,
    pub(super) servers: Arc<dyn ServerHost>,
    pub(super) store: Arc<dyn ConnectionStore>,
    pub(super) bus: EventBus,
    pub(super) known: Arc<KnownServices>,
    pub(super) permissions: OnceLock<PermissionGate>,
    pub(super) vault: OnceLock<Arc<dyn ConnectionVault>>,
    pub(super) consent: OnceLock<Arc<dyn ConnectionConsent>>,
    pub(super) account_connector: OnceLock<Arc<dyn AccountConnector>>,
    pub(super) entries: Mutex<BTreeMap<ConnectionId, Entry>>,
    pub(super) accounts: Mutex<Vec<AccountEntry>>,
    /// One change at a time: a connect racing a remove of the same
    /// connection would leave a server without its record.
    pub(super) changes: tokio::sync::Mutex<()>,
}

impl Inner {
    /// Keeps the address of `id`'s account, or that it is not known.
    pub(super) fn set_account(&self, id: &ConnectionId, account: Option<AccountAddress>) {
        if let Some(entry) = self.entries.lock().get_mut(id) {
            entry.account = account;
        }
    }

    /// Sets `id`'s state and publishes it, unless the connection is gone.
    pub(crate) fn set_state(&self, id: &ConnectionId, state: ConnectionState) {
        {
            let mut entries = self.entries.lock();
            let Some(entry) = entries.get_mut(id) else {
                return;
            };
            if let ConnectionState::Connected { tools } = &state {
                for tool in tools {
                    if !entry.tools.contains(&tool.name) {
                        entry.tools.push(tool.name.clone());
                    }
                }
            }
            let changed = entry.state.send_if_modified(|current| {
                let changes = *current != state;
                if changes {
                    current.clone_from(&state);
                }
                changes
            });
            if !changed {
                return;
            }
        }
        self.bus.publish(
            None,
            Event::ConnectionState {
                // A copy: the event owns the id.
                connection_id: id.clone(),
                state,
            },
        );
    }
}

/// The error of an `id` no connection has.
pub(super) fn unknown(id: &ConnectionId) -> CommandError {
    CommandError::UnknownConnection {
        connection_id: id.clone(),
    }
}

/// Runs `work` on the store off the async threads (blocking file I/O).
pub(super) async fn blocking(
    work: impl FnOnce() -> Result<(), StoreError> + Send + 'static,
) -> Result<(), CommandError> {
    let failed = match tokio::task::spawn_blocking(work).await {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(err)) => err.to_string(),
        Err(err) => err.to_string(),
    };
    tracing::warn!(error = %failed, "the connections cannot be recorded");
    Err(CommandError::ConnectionsUnavailable)
}

/// Erases `names` from `vault` for `id`, logging each failure without the
/// value.
pub(super) async fn clear_names(
    vault: &Arc<dyn ConnectionVault>,
    id: &ConnectionId,
    names: &[ConnectionEnvName],
) {
    for name in names {
        let vault_for_clear = Arc::clone(vault);
        // Copies: the blocking task owns its names.
        let id_for_clear = id.clone();
        let secret = ConnectionSecret::Environment(name.clone());
        let result =
            tokio::task::spawn_blocking(move || vault_for_clear.clear(&id_for_clear, &secret))
                .await;
        let error = match result {
            Ok(Ok(())) => continue,
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        tracing::warn!(
            connection_id = %id,
            error = %error,
            "a local connection's variable could not be erased"
        );
    }
}

/// Erases the variables of a removed local connection.
pub(super) async fn clear_env_secrets(inner: &Inner, connection: &Connection) {
    let Connection::Local { id, env, .. } = connection else {
        return;
    };
    let Some(vault) = inner.vault.get().cloned() else {
        return;
    };
    clear_names(&vault, id, env).await;
}
