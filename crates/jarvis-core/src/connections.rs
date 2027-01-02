//! [`ConnectionHost`]: the connections to MCP servers, online (ADR-0238) or
//! local programs over stdio (ADR-0238), beside the plugins. The user adds
//! one by its address or, after confirming the exact command in a native
//! dialog, by its program; connects it (signing in in the browser when its
//! server asks), disconnects it or removes it; its state is published as
//! `connection.state` and listed by `connection.list`. The servers Jarvis
//! knows are offered by `connection.catalogue` (ADR-0238).
//!
//! A connected server's tools go into the engine through the
//! [`ServerHost`] port, under the connection's owner id, and are reviewed
//! by the same permission gate as a plugin's: their output is untrusted
//! (ADR-0240). The server is reached through the [`McpConnector`] port,
//! its records kept through the [`ConnectionStore`] port: the core opens
//! no socket and reads no file.

use std::sync::Arc;

use jarvis_protocol::{
    AccountConnector, Command, CommandError, CommandOutcome, Connection, ConnectionConsent,
    ConnectionId, ConnectionInfo, ConnectionState, ConnectionStore, ConnectionText, ConnectionUrl,
    ConnectionVault, Event, KnownServices, McpConnector, ServerHost,
};
use parking_lot::Mutex;
use uuid::Uuid;

use crate::events::EventBus;
use crate::permissions::PermissionGate;

mod accounts;
mod linked;
mod local;
mod policy;
mod proposed;
mod run;
mod search;
mod state;
mod words;

#[cfg(test)]
mod tests;

pub use run::CONNECT_TIMEOUT;
pub use search::ServerSearch;
use state::{Entry, Inner, blocking, clear_env_secrets, unknown};

/// Hosts the connections.
#[derive(Clone)]
pub struct ConnectionHost {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for ConnectionHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionHost").finish_non_exhaustive()
    }
}

impl ConnectionHost {
    /// A host for the `recorded` connections, none connected yet:
    /// [`start`](Self::start) does. Their servers are reached through
    /// `connector`, their tools given to `servers`, and the catalogue comes
    /// from `known` (ADR-0238).
    pub fn new(
        connector: Arc<dyn McpConnector>,
        servers: Arc<dyn ServerHost>,
        store: Arc<dyn ConnectionStore>,
        bus: EventBus,
        recorded: Vec<Connection>,
        known: Arc<KnownServices>,
    ) -> Self {
        let entries = recorded
            .into_iter()
            .map(|connection| known.moved(connection))
            .map(|connection| (connection.id().clone(), Entry::disconnected(connection)))
            .collect();
        Self {
            inner: Arc::new(Inner {
                connector,
                servers,
                store,
                bus,
                known,
                permissions: std::sync::OnceLock::new(),
                vault: std::sync::OnceLock::new(),
                consent: std::sync::OnceLock::new(),
                account_connector: std::sync::OnceLock::new(),
                entries: Mutex::new(entries),
                accounts: Mutex::new(Vec::new()),
                changes: tokio::sync::Mutex::new(()),
            }),
        }
    }

    /// Gives the host the permission gate whose rules a removed connection
    /// forgets (ADR-0239).
    #[must_use]
    pub fn with_permissions(self, permissions: PermissionGate) -> Self {
        if self.inner.permissions.set(permissions).is_err() {
            tracing::warn!("the connection host already has a permission gate");
        }
        self
    }

    /// Gives the host the vault where a local connection's variable values
    /// are kept; without it, `connection.add_local` records nothing.
    #[must_use]
    pub fn with_vault(self, vault: Arc<dyn ConnectionVault>) -> Self {
        if self.inner.vault.set(vault).is_err() {
            tracing::warn!("the connection host already has a vault");
        }
        self
    }

    /// Gives the host the connector that signs plugins in to their accounts
    /// and lends their short tokens; without it, `account.*` is unavailable.
    #[must_use]
    pub fn with_accounts(self, connector: Arc<dyn AccountConnector>) -> Self {
        if self.inner.account_connector.set(connector).is_err() {
            tracing::warn!("the connection host already has an account connector");
        }
        self
    }

    /// Gives the host the native dialog that confirms a local program;
    /// without it, `connection.add_local` records nothing.
    #[must_use]
    pub fn with_consent(self, consent: Arc<dyn ConnectionConsent>) -> Self {
        if self.inner.consent.set(consent).is_err() {
            tracing::warn!("the connection host already has a consent dialog");
        }
        self
    }

    /// Connects every recorded connection, each on its own and without a
    /// browser: one whose server asks for a sign-in stays disconnected
    /// until the user connects it. Returns at once.
    pub fn start(&self) {
        let mut entries = self.inner.entries.lock();
        for entry in entries.values_mut() {
            if entry.run.is_none() {
                entry.run = Some(run::launch(&self.inner, entry.connection.clone(), false));
            }
        }
    }

    /// Every connection with its state (`connection.list`).
    #[must_use]
    pub fn list(&self) -> Vec<ConnectionInfo> {
        self.inner
            .entries
            .lock()
            .values()
            .map(|entry| ConnectionInfo {
                connection: entry.connection.clone(),
                state: entry.state.borrow().clone(),
                home: self
                    .inner
                    .connector
                    .home_line(&entry.connection)
                    .then(|| entry.connection.id().owner()),
            })
            .collect()
    }

    /// What `url`'s server says of itself before any connection
    /// (`connection.inspect`): whether it asks for a sign-in, and how.
    ///
    /// # Errors
    ///
    /// [`CommandError::ConnectionFailed`] when its metadata cannot be read.
    pub async fn inspect(&self, url: &ConnectionUrl) -> Result<CommandOutcome, CommandError> {
        match self.inner.connector.inspect(url).await {
            Ok(metadata) => Ok(CommandOutcome::ConnectionMetadata { metadata }),
            Err(err) => Err(CommandError::ConnectionFailed {
                failure: run::failure(&err, "inspect"),
            }),
        }
    }

    /// Records a new connection, disconnected (`connection.add`); the user
    /// connects it next.
    ///
    /// # Errors
    ///
    /// [`CommandError::ConnectionExists`] when a connection already has
    /// this address, [`CommandError::ConnectionsUnavailable`] when it
    /// cannot be recorded.
    pub async fn add(
        &self,
        name: ConnectionText,
        url: ConnectionUrl,
        publisher: Option<ConnectionText>,
    ) -> Result<CommandOutcome, CommandError> {
        let connection = self.record(name, url, publisher).await?;
        Ok(CommandOutcome::Connection { connection })
    }

    /// Records a new connection, disconnected, and publishes its state.
    async fn record(
        &self,
        name: ConnectionText,
        url: ConnectionUrl,
        publisher: Option<ConnectionText>,
    ) -> Result<ConnectionInfo, CommandError> {
        let _changing = self.inner.changes.lock().await;
        if let Some(existing) = self
            .inner
            .entries
            .lock()
            .values()
            .find(|entry| entry.connection.url() == Some(&url))
        {
            return Err(CommandError::ConnectionExists {
                connection_id: existing.connection.id().clone(),
            });
        }
        let connection = Connection::Online {
            id: ConnectionId::new(Uuid::now_v7().to_string()),
            name,
            url,
            publisher,
        };
        let store = Arc::clone(&self.inner.store);
        let saved = connection.clone();
        blocking(move || store.save_connection(&saved)).await?;
        let info = ConnectionInfo {
            connection: connection.clone(),
            state: ConnectionState::Disconnected,
            home: self
                .inner
                .connector
                .home_line(&connection)
                .then(|| connection.id().owner()),
        };
        self.inner
            .entries
            .lock()
            .insert(connection.id().clone(), Entry::disconnected(connection));
        self.inner.bus.publish(
            None,
            Event::ConnectionState {
                connection_id: info.connection.id().clone(),
                state: info.state.clone(),
            },
        );
        Ok(info)
    }

    /// Connects `id` (`connection.connect`), opening the sign-in page in
    /// the browser when its server asks for one. Returns once it is
    /// connecting; `connection.state` says the rest. A connection already
    /// connecting or connected is left as it is.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownConnection`] when no connection has this id.
    pub async fn connect(&self, id: &ConnectionId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        let mut entries = self.inner.entries.lock();
        let entry = entries.get_mut(id).ok_or_else(|| unknown(id))?;
        let running = entry
            .run
            .as_ref()
            .is_some_and(|run| !run.task.is_finished());
        if !running {
            entry.run = Some(run::launch(&self.inner, entry.connection.clone(), true));
        }
        Ok(())
    }

    /// Disconnects `id` and signs out of its server (`connection.disconnect`):
    /// its tools are gone and its tokens forgotten when this returns.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownConnection`] when no connection has this id.
    pub async fn disconnect(&self, id: &ConnectionId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        self.stop(id).await?;
        let connection = self
            .inner
            .entries
            .lock()
            .get(id)
            .map(|entry| entry.connection.clone())
            .ok_or_else(|| unknown(id))?;
        // A local connection keeps its variables until it is removed.
        if !connection.is_local() {
            self.forget_tokens(&connection).await;
        }
        self.inner.set_state(id, ConnectionState::Disconnected);
        Ok(())
    }

    /// Disconnects `id`, signs out and removes its record
    /// (`connection.remove`); `connection.removed` follows.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownConnection`] when no connection has this id,
    /// [`CommandError::ConnectionsUnavailable`] when its record cannot be
    /// removed: it is then kept, disconnected.
    pub async fn remove(&self, id: &ConnectionId) -> Result<(), CommandError> {
        let _changing = self.inner.changes.lock().await;
        self.stop(id).await?;
        let connection = self
            .inner
            .entries
            .lock()
            .get(id)
            .map(|entry| entry.connection.clone())
            .ok_or_else(|| unknown(id))?;
        self.inner.set_state(id, ConnectionState::Disconnected);
        let store = Arc::clone(&self.inner.store);
        // Copies: the blocking task and the event each own the id, the caller lends it.
        let removed = id.clone();
        blocking(move || store.remove_connection(&removed)).await?;
        let removed = self.inner.entries.lock().remove(id);
        let tools = removed.map_or_else(Vec::new, |entry| entry.tools);
        if let Some(permissions) = self.inner.permissions.get() {
            permissions.forget_tools(&tools).await;
        }
        // The record is removed first, then its secrets by name; a failure
        // to erase one is logged and keeps the removal (ADR-0238).
        if connection.is_local() {
            clear_env_secrets(&self.inner, &connection).await;
        } else {
            self.forget_tokens(&connection).await;
        }
        self.inner.bus.publish(
            None,
            Event::ConnectionRemoved {
                connection_id: id.clone(),
            },
        );
        Ok(())
    }

    /// Stops every connection as Jarvis exits, their records and tokens
    /// kept. Their servers are gone when this returns.
    pub async fn shutdown(&self) {
        let _changing = self.inner.changes.lock().await;
        let ids: Vec<ConnectionId> = self.inner.entries.lock().keys().cloned().collect();
        for id in ids {
            if let Err(err) = self.stop(&id).await {
                tracing::debug!(error = %err, "a connection went away while stopping");
            }
        }
    }

    /// Cancels `id`'s task, waits for it, and takes its server's tools out.
    async fn stop(&self, id: &ConnectionId) -> Result<(), CommandError> {
        let run = {
            let mut entries = self.inner.entries.lock();
            let entry = entries.get_mut(id).ok_or_else(|| unknown(id))?;
            entry.run.take()
        };
        if let Some(run) = run {
            run.cancel.cancel();
            if let Err(err) = run.task.await
                && err.is_panic()
            {
                tracing::error!(connection_id = %id, "the connection's task panicked");
            }
        }
        self.inner.servers.detach(&id.owner()).await;
        Ok(())
    }

    /// Forgets `connection`'s sign-in tokens. A failure leaves them in the
    /// credential store, logged: the connection is still disconnected.
    async fn forget_tokens(&self, connection: &Connection) {
        if let Err(err) = self.inner.connector.forget(connection).await {
            run::log_failure(&err, "forget");
        }
    }

    /// Handles the `connection.*` commands; gives any other command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not the host's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let done = |result: Result<(), CommandError>| match result {
            Ok(()) => CommandOutcome::Accepted,
            Err(error) => CommandOutcome::Rejected { error },
        };
        let answer = |result: Result<CommandOutcome, CommandError>| {
            result.unwrap_or_else(|error| CommandOutcome::Rejected { error })
        };
        Ok(match command {
            Command::ConnectionList => CommandOutcome::Connections {
                connections: self.list(),
            },
            Command::ConnectionCatalogue => CommandOutcome::ConnectionCatalogue {
                entries: self.inner.offered().collect(),
            },
            Command::ConnectionInspect { url } => answer(self.inspect(&url).await),
            Command::ConnectionAdd {
                name,
                url,
                publisher,
            } => answer(self.add(name, url, publisher).await),
            Command::ConnectionAddLocal {
                name,
                command,
                args,
                env,
            } => answer(self.add_local(name, command, args, env).await),
            Command::ConnectionConnect { connection_id } => {
                done(self.connect(&connection_id).await)
            }
            Command::ConnectionDisconnect { connection_id } => {
                done(self.disconnect(&connection_id).await)
            }
            Command::ConnectionRemove { connection_id } => done(self.remove(&connection_id).await),
            Command::AccountList => CommandOutcome::Accounts {
                accounts: self.list_accounts().await,
            },
            Command::AccountLink {
                plugin_id,
                account_id,
            } => done(self.link_account(&plugin_id, &account_id)),
            Command::AccountUnlink {
                plugin_id,
                account_id,
            } => done(self.unlink_account(&plugin_id, &account_id).await),
            other => return Err(other),
        })
    }
}
