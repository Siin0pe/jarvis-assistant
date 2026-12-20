//! What the connection host and its tasks share: each connection's entry
//! and run, under the host's lock. A leaf the host, its run task and the
//! proposed connections import.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{
    Connection, ConnectionId, ConnectionState, ConnectionStore, Event, Lang, McpConnector,
    ServerHost,
};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;

/// One connection and what runs for it.
pub(super) struct Entry {
    pub(super) connection: Connection,
    pub(super) state: ConnectionState,
    pub(super) run: Option<Run>,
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
