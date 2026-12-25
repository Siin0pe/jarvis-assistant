//! What the connection host and its tasks share: each connection's entry
//! and run, under the host's lock. A leaf the host, its run task and the
//! proposed connections import.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{
    CommandError, Connection, ConnectionId, ConnectionState, ConnectionStore, Event, Lang,
    McpConnector, ServerHost,
};
use parking_lot::Mutex;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;

/// One connection and what runs for it.
pub(super) struct Entry {
    pub(super) connection: Connection,
    /// Watched by who waits for it to connect (`linked`).
    pub(super) state: watch::Sender<ConnectionState>,
    pub(super) run: Option<Run>,
}

impl Entry {
    /// `connection`, neither connected nor connecting.
    pub(super) fn disconnected(connection: Connection) -> Self {
        Self {
            connection,
            state: watch::Sender::new(ConnectionState::Disconnected),
            run: None,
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

/// What the host and its tasks share.
pub(crate) struct Inner {
    pub(super) connector: Arc<dyn McpConnector>,
    pub(super) servers: Arc<dyn ServerHost>,
    pub(super) store: Arc<dyn ConnectionStore>,
    pub(super) bus: EventBus,
    pub(super) language: Lang,
    pub(super) entries: Mutex<BTreeMap<ConnectionId, Entry>>,
    /// One change at a time: a connect racing a remove of the same
    /// connection would leave a server without its record.
    pub(super) changes: tokio::sync::Mutex<()>,
}

impl Inner {
    /// Sets `id`'s state and publishes it, unless the connection is gone.
    pub(crate) fn set_state(&self, id: &ConnectionId, state: ConnectionState) {
        {
            let entries = self.entries.lock();
            let Some(entry) = entries.get(id) else {
                return;
            };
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
