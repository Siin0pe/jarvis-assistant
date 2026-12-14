//! [`ConnectionHost`]: the connections to MCP servers online (ADR-0102),
//! beside the plugins. The user adds one by its address, connects it
//! (signing in in the browser when its server asks), disconnects it or
//! removes it; its state is published as `connection.state` and listed by
//! `connection.list`. The servers Jarvis knows are offered by
//! `connection.catalogue` (ADR-0104).
//!
//! A connected server's tools go into the engine through the
//! [`ServerHost`] port, under the connection's owner id, and are reviewed
//! by the same permission gate as a plugin's: their output is untrusted
//! (ADR-0030). The server is reached through the [`McpConnector`] port,
//! its records kept through the [`ConnectionStore`] port: the core opens
//! no socket and reads no file.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Connection, ConnectionId, ConnectionInfo,
    ConnectionState, ConnectionStore, ConnectionText, ConnectionUrl, Event, Lang, McpConnector,
    ServerHost,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::events::EventBus;

mod catalogue;
mod policy;
mod proposed;
mod run;

#[cfg(test)]
mod tests;

pub use run::CONNECT_TIMEOUT;

/// One connection and what runs for it.
struct Entry {
    connection: Connection,
    state: ConnectionState,
    run: Option<Run>,
}

/// The task that connects a connection and watches its server.
struct Run {
    cancel: CancellationToken,
    task: JoinHandle<()>,
}

/// What the host and its tasks share.
pub(crate) struct Inner {
    connector: Arc<dyn McpConnector>,
    servers: Arc<dyn ServerHost>,
    store: Arc<dyn ConnectionStore>,
    bus: EventBus,
    language: Lang,
    entries: Mutex<BTreeMap<ConnectionId, Entry>>,
    /// One change at a time: a connect racing a remove of the same
    /// connection would leave a server without its record.
    changes: tokio::sync::Mutex<()>,
}

impl Inner {
    /// Sets `id`'s state and publishes it, unless the connection is gone.
    pub(crate) fn set_state(&self, id: &ConnectionId, state: ConnectionState) {
        {
            let mut entries = self.entries.lock();
            let Some(entry) = entries.get_mut(id) else {
                return;
            };
            if entry.state == state {
                return;
            }
            entry.state = state.clone();
        }
        self.bus.publish(
            None,
            Event::ConnectionState {
                connection_id: id.clone(),
                state,
            },
        );
    }
}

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
    /// `connector`, their tools given to `servers`.
    pub fn new(
        connector: Arc<dyn McpConnector>,
        servers: Arc<dyn ServerHost>,
        store: Arc<dyn ConnectionStore>,
        bus: EventBus,
        language: Lang,
        recorded: Vec<Connection>,
    ) -> Self {
        let entries = recorded
            .into_iter()
            .map(|connection| {
                let entry = Entry {
                    connection,
                    state: ConnectionState::Disconnected,
                    run: None,
                };
                (entry.connection.id.clone(), entry)
            })
            .collect();
        Self {
            inner: Arc::new(Inner {
                connector,
                servers,
                store,
                bus,
                language,
                entries: Mutex::new(entries),
                changes: tokio::sync::Mutex::new(()),
            }),
        }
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
                state: entry.state.clone(),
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
            .find(|entry| entry.connection.url == url)
        {
            return Err(CommandError::ConnectionExists {
                connection_id: existing.connection.id.clone(),
            });
        }
        let connection = Connection {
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
        };
        self.inner.entries.lock().insert(
            connection.id.clone(),
            Entry {
                connection,
                state: ConnectionState::Disconnected,
                run: None,
            },
        );
        self.inner.bus.publish(
            None,
            Event::ConnectionState {
                connection_id: info.connection.id.clone(),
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
        self.forget(id).await;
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
        self.forget(id).await;
        self.inner.set_state(id, ConnectionState::Disconnected);
        let store = Arc::clone(&self.inner.store);
        let removed = id.clone();
        blocking(move || store.remove_connection(&removed)).await?;
        self.inner.entries.lock().remove(id);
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

    /// Forgets `id`'s tokens. A failure leaves them in the credential
    /// store, logged: the connection is still disconnected.
    async fn forget(&self, id: &ConnectionId) {
        let connection = self
            .inner
            .entries
            .lock()
            .get(id)
            .map(|entry| entry.connection.clone());
        let Some(connection) = connection else {
            return;
        };
        if let Err(err) = self.inner.connector.forget(&connection).await {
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
                entries: catalogue::entries(),
            },
            Command::ConnectionInspect { url } => answer(self.inspect(&url).await),
            Command::ConnectionAdd {
                name,
                url,
                publisher,
            } => answer(self.add(name, url, publisher).await),
            Command::ConnectionConnect { connection_id } => {
                done(self.connect(&connection_id).await)
            }
            Command::ConnectionDisconnect { connection_id } => {
                done(self.disconnect(&connection_id).await)
            }
            Command::ConnectionRemove { connection_id } => done(self.remove(&connection_id).await),
            other => return Err(other),
        })
    }
}

/// Runs `work` on the store off the async threads (blocking file I/O).
async fn blocking(
    work: impl FnOnce() -> Result<(), jarvis_protocol::StoreError> + Send + 'static,
) -> Result<(), CommandError> {
    let failed = match tokio::task::spawn_blocking(work).await {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(err)) => err.to_string(),
        Err(err) => err.to_string(),
    };
    tracing::warn!(error = %failed, "the connections cannot be recorded");
    Err(CommandError::ConnectionsUnavailable)
}

fn unknown(id: &ConnectionId) -> CommandError {
    CommandError::UnknownConnection {
        connection_id: id.clone(),
    }
}
