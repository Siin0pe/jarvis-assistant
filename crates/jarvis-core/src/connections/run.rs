//! The task of one connection: connects its server, signs in when it asks
//! and the user is there, gives its tools to the engine, then watches it
//! until it stops or the task is cancelled.

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    AttachedServer, ConnectError, Connection, ConnectionFailure, ConnectionId, ConnectionState,
    ConnectionTool, KnownServices, McpSession, PermissionReason, ToolPolicy, ToolSpec,
};
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use super::state::{Inner, Run};
use super::{policy, words};
use crate::plugins::restarts::{AfterCrash, Restarts};

/// How long reaching a connection's server and listing its tools may take:
/// 30 s, a plugin server's start (spec §6.4). The sign-in in the browser is
/// not counted: it waits for the user, within the connector's own limit.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// Starts `connection`'s task. `interactive` when the user asked: only then
/// may a sign-in page open in the browser.
pub(super) fn launch(inner: &Arc<Inner>, connection: Connection, interactive: bool) -> Run {
    let cancel = CancellationToken::new();
    let span = tracing::info_span!("connection", connection_id = %connection.id());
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
    let id = connection.id().clone();
    let local = connection.is_local();
    let mut restarts = Restarts::default();
    let mut restarting = false;
    loop {
        let outcome = cancel
            .run_until_cancelled(connected(&inner, &connection, interactive))
            .await;
        let Some(outcome) = outcome else {
            return;
        };
        let session = match outcome {
            Ok(session) => session,
            Err(state) => {
                if restarting && local {
                    if let Err(state) = restarted_after_failure(&id, state, &mut restarts, &inner) {
                        inner.set_state(&id, state);
                        return;
                    }
                    continue;
                }
                inner.set_state(&id, state);
                return;
            }
        };
        if cancel.is_cancelled() {
            session.stop().await;
            return;
        }
        // A copy: the engine takes the session.
        inner.set_account(&id, session.account().cloned());
        let (tools, policies) = describe_tools(&inner.known, &connection, session.tools());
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
        if cancel.is_cancelled() {
            inner.servers.detach(&owner).await;
            return;
        }
        if local {
            restarts.started(tokio::time::Instant::now());
        }
        tracing::info!(tools = tools.len(), "connection ready");
        inner.set_state(&id, ConnectionState::Connected { tools });
        let stopped = cancel
            .run_until_cancelled(inner.servers.stopped(&owner))
            .await;
        let Some(Some(exit)) = stopped else {
            return;
        };
        tracing::warn!(status = %exit.status, "the connection's server went away");
        inner.servers.detach(&owner).await;
        if cancel.is_cancelled() {
            return;
        }
        if !local {
            inner.set_state(
                &id,
                ConnectionState::Failed {
                    failure: ConnectionFailure::Lost,
                },
            );
            return;
        }
        match restarts.crashed(tokio::time::Instant::now()) {
            AfterCrash::Restart(_attempt) => {
                restarting = true;
                inner.set_state(&id, ConnectionState::Connecting);
            }
            AfterCrash::GiveUp => {
                inner.set_state(
                    &id,
                    ConnectionState::Failed {
                        failure: ConnectionFailure::Lost,
                    },
                );
                return;
            }
        }
    }
}

/// The tools and gate policies of a connected session.
fn describe_tools(
    known: &KnownServices,
    connection: &Connection,
    specs: &[ToolSpec],
) -> (Vec<ConnectionTool>, Vec<ToolPolicy>) {
    let local = connection.is_local();
    let url = connection.url();
    let server = url.and_then(|url| known.server(url));
    let tools = specs
        .iter()
        .map(|spec| ConnectionTool {
            name: spec.name.clone(),
            description: spec.description.clone(),
            confirm: Some(if local {
                PermissionReason::OnlineService
            } else {
                policy::reason(server, &spec.name)
            }),
            suggestion: url.and_then(|url| known.suggestion(url, &spec.name)),
        })
        .collect();
    let unnamed = words::unnamed(server, specs);
    if !unnamed.is_empty() {
        tracing::warn!(tools = ?unnamed, "tools of a known server have no words of their own");
    }
    let policies = specs
        .iter()
        .map(|spec| {
            if local {
                policy::for_local_tool(spec)
            } else {
                policy::for_tool(server, spec)
            }
        })
        .collect();
    (tools, policies)
}

/// A restart attempt of a local server that could not connect: counts as a
/// crash, and gives the failure when no restart is left.
fn restarted_after_failure(
    id: &ConnectionId,
    state: ConnectionState,
    restarts: &mut Restarts,
    inner: &Inner,
) -> Result<(), ConnectionState> {
    match restarts.crashed(tokio::time::Instant::now()) {
        AfterCrash::Restart(_attempt) => {
            inner.set_state(id, ConnectionState::Connecting);
            Ok(())
        }
        AfterCrash::GiveUp => Err(state),
    }
}

/// Connects `connection`, signing in first when its server asks and
/// `interactive`; the state to publish when it cannot.
async fn connected(
    inner: &Inner,
    connection: &Connection,
    interactive: bool,
) -> Result<Box<dyn McpSession>, ConnectionState> {
    let id = connection.id();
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
