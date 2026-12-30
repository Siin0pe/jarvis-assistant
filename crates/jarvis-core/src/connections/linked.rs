//! Linking an account of the catalogue for a request (ADR-0134): the model's
//! `connections.link`, once the user confirmed it on its card. The account
//! is recorded unless it is already, then connected as « Lier » does in
//! « Fonctions », its sign-in page opening in the browser; the caller
//! follows the connection's state until it is linked or cannot be.

use jarvis_protocol::{CatalogueEntry, CatalogueId, CommandError, ConnectionId, ConnectionState};
use tokio::sync::watch;

use super::state::{Inner, unknown};
use super::{ConnectionHost, run};
use crate::connections_tool::{LinkableAccount, Linking};

impl Inner {
    /// The accounts of the catalogue the user can link: those this build
    /// can sign in to and that are not connected.
    pub(super) fn unlinked(&self) -> Vec<LinkableAccount> {
        let entries = self.entries.lock();
        self.offered()
            .filter(|account| {
                !entries.values().any(|entry| {
                    entry.connection.url() == Some(&account.url) && entry.is_connected()
                })
            })
            .map(|account| {
                let recorded = entries
                    .values()
                    .any(|entry| entry.connection.url() == Some(&account.url));
                let mailbox = self
                    .known
                    .service(&account.id)
                    .is_some_and(|server| server.mailbox);
                LinkableAccount {
                    id: account.id,
                    name: account.connection_name,
                    recorded,
                    mailbox,
                }
            })
            .collect()
    }

    /// The catalogue, without the servers this build cannot sign in to.
    pub(super) fn offered(&self) -> impl Iterator<Item = CatalogueEntry> {
        self.known
            .entries()
            .filter(|entry| self.connector.can_sign_in(&entry.url))
            // A copy: the callers own their entries, `self.known` keeps the list.
            .cloned()
    }
}

impl ConnectionHost {
    /// Records `account`'s connection unless it is already, and connects
    /// it; gives its state to follow.
    pub(super) async fn link(&self, account: CatalogueId) -> Result<Linking, String> {
        let Some(CatalogueEntry {
            connection_name: name,
            url,
            publisher,
            ..
        }) = self.inner.offered().find(|entry| entry.id == account)
        else {
            return Err("this account cannot be linked with this build of Jarvis".to_owned());
        };
        let id = match self.record(name.clone(), url, Some(publisher)).await {
            Ok(info) => info.connection.id().clone(),
            Err(CommandError::ConnectionExists { connection_id }) => connection_id,
            Err(err) => {
                tracing::warn!(error = %err, "an account to link cannot be recorded");
                return Err(format!("the {name} connection could not be recorded"));
            }
        };
        match self.sign_in(&id).await {
            Ok(state) => Ok(Linking { name, state }),
            Err(err) => {
                tracing::warn!(error = %err, "an account to link did not start connecting");
                Err(format!("the {name} connection was removed meanwhile"))
            }
        }
    }

    /// Connects `id` with the user there to sign in, and gives its state to
    /// follow, which is no longer `Disconnected` when this returns. A
    /// connected one is left as it is; any other attempt gives way: the
    /// silent one of the start opens no sign-in page, and the page of a
    /// sign-in left without an answer may be closed.
    pub(super) async fn sign_in(
        &self,
        id: &ConnectionId,
    ) -> Result<watch::Receiver<ConnectionState>, CommandError> {
        let _changing = self.inner.changes.lock().await;
        let (state, connected) = {
            let entries = self.inner.entries.lock();
            let entry = entries.get(id).ok_or_else(|| unknown(id))?;
            (entry.state.subscribe(), entry.is_connected())
        };
        if connected {
            return Ok(state);
        }
        self.stop(id).await?;
        self.inner.set_state(id, ConnectionState::Connecting);
        let mut entries = self.inner.entries.lock();
        let entry = entries.get_mut(id).ok_or_else(|| unknown(id))?;
        entry.run = Some(run::launch(&self.inner, entry.connection.clone(), true));
        Ok(state)
    }
}
