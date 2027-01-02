//! A local MCP server the user adds as a program (ADR-0238):
//! `connection.add_local` confirms the exact command in the shell's native
//! dialog, records the variable names in `config.toml` and their values in
//! the vault, the vault first, all under the host's `changes` lock.

use std::sync::Arc;

use jarvis_protocol::{
    CommandError, CommandOutcome, Connection, ConnectionArgument, ConnectionCommand,
    ConnectionEnvName, ConnectionEnvVariable, ConnectionFailure, ConnectionId, ConnectionInfo,
    ConnectionSecret, ConnectionState, ConnectionText, Event, validate_local,
};
use uuid::Uuid;

use super::ConnectionHost;
use super::state::{Entry, blocking, clear_names};

/// What the user refused, or a host with no dialog to show.
fn not_confirmed() -> CommandError {
    CommandError::ConnectionNotConfirmed
}

fn vault_unavailable() -> CommandError {
    CommandError::ConnectionFailed {
        failure: ConnectionFailure::VaultUnavailable,
    }
}

impl ConnectionHost {
    /// Records a local connection, disconnected (`connection.add_local`).
    /// The user confirms the exact command in a native dialog first; a
    /// refusal or no dialog records nothing. The vault is written before
    /// `config.toml`; if the record fails, the values written are erased.
    ///
    /// # Errors
    ///
    /// [`CommandError::InvalidArgument`] when the program, its arguments or
    /// its variables break a bound; [`CommandError::ConnectionNotConfirmed`]
    /// when the dialog is refused or absent;
    /// [`CommandError::ConnectionExists`] when a local connection runs the
    /// same program with the same arguments; [`CommandError::ConnectionFailed`]
    /// with `vault_unavailable` when the vault refuses a value;
    /// [`CommandError::ConnectionsUnavailable`] when the record cannot be
    /// written.
    pub async fn add_local(
        &self,
        name: ConnectionText,
        command: ConnectionCommand,
        args: Vec<ConnectionArgument>,
        env: Vec<ConnectionEnvVariable>,
    ) -> Result<CommandOutcome, CommandError> {
        // Kept for the record while the loop moves each variable to the vault.
        let names: Vec<ConnectionEnvName> = env.iter().map(|var| var.name.clone()).collect();
        validate_local(&command, &args, &names).map_err(|err| CommandError::InvalidArgument {
            reason: err.to_string(),
        })?;
        if let Some(existing) = self.duplicate_local(&command, &args) {
            return Err(CommandError::ConnectionExists {
                connection_id: existing,
            });
        }
        let consent = self
            .inner
            .consent
            .get()
            .cloned()
            .ok_or_else(not_confirmed)?;
        // The dialog waits for the user, out of the lock that serialises the
        // connection records.
        if !consent.confirm_local(&command, &args).await {
            return Err(not_confirmed());
        }
        let _changing = self.inner.changes.lock().await;
        if let Some(existing) = self.duplicate_local(&command, &args) {
            return Err(CommandError::ConnectionExists {
                connection_id: existing,
            });
        }
        let vault = self
            .inner
            .vault
            .get()
            .cloned()
            .ok_or_else(vault_unavailable)?;
        let id = ConnectionId::new(Uuid::now_v7().to_string());
        let connection = Connection::local(id, name, command, args, names).map_err(|err| {
            CommandError::InvalidArgument {
                reason: err.to_string(),
            }
        })?;
        let mut saved: Vec<ConnectionEnvName> = Vec::new();
        for var in env {
            let vault_for_save = Arc::clone(&vault);
            // Copies: the blocking task owns its names.
            let id_for_save = connection.id().clone();
            let secret = ConnectionSecret::Environment(var.name.clone());
            let value = String::from(var.value);
            let result = tokio::task::spawn_blocking(move || {
                vault_for_save.save(&id_for_save, &secret, &value)
            })
            .await;
            let saved_ok = matches!(result, Ok(Ok(())));
            if saved_ok {
                saved.push(var.name);
            } else {
                clear_names(&vault, connection.id(), &saved).await;
                tracing::warn!(
                    connection_id = %connection.id(),
                    "a local connection's variables cannot be kept in the vault"
                );
                return Err(vault_unavailable());
            }
        }
        let store = Arc::clone(&self.inner.store);
        // Copy: the blocking task owns its record.
        let saved_connection = connection.clone();
        if let Err(err) = blocking(move || store.save_connection(&saved_connection)).await {
            clear_names(&vault, connection.id(), &saved).await;
            return Err(err);
        }
        let info = ConnectionInfo {
            // Copy: returned to the caller while the host keeps its entry.
            connection: connection.clone(),
            state: ConnectionState::Disconnected,
            home: None,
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
        Ok(CommandOutcome::Connection { connection: info })
    }

    /// The id of a local connection already running `command` with `args`.
    fn duplicate_local(
        &self,
        command: &ConnectionCommand,
        args: &[ConnectionArgument],
    ) -> Option<ConnectionId> {
        self.inner
            .entries
            .lock()
            .values()
            .find_map(|entry| match &entry.connection {
                Connection::Local {
                    id,
                    command: saved,
                    args: saved_args,
                    ..
                } if saved == command && saved_args == args => Some(id.clone()),
                Connection::Online { .. } | Connection::Local { .. } => None,
            })
    }
}
