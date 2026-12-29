//! The task of one connection: connects its server, signs in when it asks
//! and the user is there, gives its tools to the engine, then watches it
//! until it stops or the task is cancelled.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    AttachedServer, ConnectError, Connection, ConnectionFailure, ConnectionState, ConnectionTool,
    McpSession,
};
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use super::state::{Inner, Run};
use super::{catalogue, policy, words};

/// How long reaching a connection's server and listing its tools may take:
/// 30 s, a plugin server's start (spec §6.4). The sign-in in the browser is
/// not counted: it waits for the user, within the connector's own limit.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Starts `connection`'s task. `interactive` when the user asked: only then
/// may a sign-in page open in the browser.
pub(super) fn launch(inner: &Arc<Inner>, connection: Connection, interactive: bool) -> Run {
    let cancel = CancellationToken::new();
    let span = tracing::info_span!("connection", connection_id = %connection.id);
    let task = tokio::spawn(
        run(Arc::clone(inner), connection, interactive, cancel.clone()).instrument(span),
    );
    Run { cancel, task }
}

/// Logs `err`'s detail, which is for the log only, and gives its failure.
pub(super) fn failure(err: &ConnectError, step: &str) -> ConnectionFailure {
    log_failure(err, step);
    match err {
        ConnectError::AuthorizationRequired => ConnectionFailure::AuthorizationRefused,
        ConnectError::Failed { failure, .. } => *failure,
    }
}

/// Logs `err`, its detail free of any token or server text (the
/// connector's guarantee).
pub(super) fn log_failure(err: &ConnectError, step: &str) {
    match err {
        ConnectError::AuthorizationRequired => {
            tracing::info!(step, "the server asks for a sign-in");
        }
        ConnectError::Failed { failure, detail } => {
            tracing::warn!(step, ?failure, detail = %detail, "connection failed");
        }
    }
}

async fn run(
    inner: Arc<Inner>,
    connection: Connection,
    interactive: bool,
    cancel: CancellationToken,
) {
    let id = connection.id.clone();
    let Some(outcome) = cancel
        .run_until_cancelled(connected(&inner, &connection, interactive))
        .await
    else {
        return;
    };
    let session = match outcome {
        Ok(session) => session,
        Err(state) => {
            inner.set_state(&id, state);
            return;
        }
    };
    let server = catalogue::server(&connection.url);
    let tools: Vec<ConnectionTool> = session
        .tools()
        .iter()
        .map(|spec| ConnectionTool {
            name: spec.name.clone(),
            description: spec.description.clone(),
            confirm: Some(policy::reason(server, &spec.name)),
        })
        .collect();
    let unnamed = words::unnamed(server, session.tools());
    if !unnamed.is_empty() {
        tracing::warn!(tools = ?unnamed, "tools of a known server have no words of their own");
    }
    let policies = session
        .tools()
        .iter()
        .map(|spec| policy::for_tool(server, spec))
        .collect();
    // A copy: the engine takes the session.
    inner.set_account(&id, session.account().cloned());
    let owner = id.owner();
    let attached = inner
        .servers
        .attach(AttachedServer {
            owner: owner.clone(),
            session,
            tools: policies,
        })
        .await;
    if let Err(err) = attached {
        tracing::warn!(error = %err, "the connection's tools are refused");
        inner.set_state(
            &id,
            ConnectionState::Failed {
                failure: ConnectionFailure::ToolTaken,
            },
        );
        return;
    }
    tracing::info!(tools = tools.len(), "connection ready");
    inner.set_state(&id, ConnectionState::Connected { tools });
    let stopped = cancel
        .run_until_cancelled(inner.servers.stopped(&owner))
        .await;
    if let Some(Some(exit)) = stopped {
        tracing::warn!(status = %exit.status, "the connection's server went away");
        inner.servers.detach(&owner).await;
        inner.set_state(
            &id,
            ConnectionState::Failed {
                failure: ConnectionFailure::Lost,
            },
        );
    }
}

/// Connects `connection`, signing in first when its server asks and
/// `interactive`; the state to publish when it cannot.
async fn connected(
    inner: &Inner,
    connection: &Connection,
    interactive: bool,
) -> Result<Box<dyn McpSession>, ConnectionState> {
    let id = &connection.id;
    inner.set_state(id, ConnectionState::Connecting);
    match connect(inner, connection).await {
        Ok(session) => return Ok(session),
        Err(ConnectError::AuthorizationRequired) if interactive => {}
        Err(ConnectError::AuthorizationRequired) => {
            tracing::info!("the server asks for a sign-in: left disconnected");
            return Err(ConnectionState::Disconnected);
        }
        Err(err) => {
            return Err(ConnectionState::Failed {
                failure: failure(&err, "connect"),
            });
        }
    }
    inner.set_state(id, ConnectionState::Authorizing);
    if let Err(err) = inner
        .connector
        .authorize(connection, inner.bus.language())
        .await
    {
        return Err(ConnectionState::Failed {
            failure: failure(&err, "authorize"),
        });
    }
    inner.set_state(id, ConnectionState::Connecting);
    connect(inner, connection)
        .await
        .map_err(|err| ConnectionState::Failed {
            failure: failure(&err, "connect"),
        })
}

/// One connection attempt, within [`CONNECT_TIMEOUT`].
async fn connect(
    inner: &Inner,
    connection: &Connection,
) -> Result<Box<dyn McpSession>, ConnectError> {
    match tokio::time::timeout(CONNECT_TIMEOUT, inner.connector.connect(connection)).await {
        Ok(result) => result,
        Err(_elapsed) => Err(ConnectError::Failed {
            failure: ConnectionFailure::TimedOut,
            detail: "the server did not answer in time".to_owned(),
        }),
    }
}
