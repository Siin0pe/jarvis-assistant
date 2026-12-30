//! What the host answers to the model's `connections.add` and
//! `connections.link` (`linked`), once the user confirmed them on their card.
//! For the first (ADR-0105, ADR-0178), the connection is recorded, then
//! connected, its sign-in page opening in the browser when its server asks
//! one; the caller follows its state.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{CatalogueId, CommandError};

use super::ConnectionHost;
use super::state::Inner;
use crate::connections_tool::{
    ConnectionControl, ConnectionLink, KnownConnection, LinkableAccount, Linking, Proposed,
};

impl ConnectionHost {
    /// Answers the `connections.add` and `connections.link` of those who hold `link`.
    pub fn answer_tool(&self, link: &ConnectionLink) {
        let control: Arc<dyn ConnectionControl> = Arc::clone(&self.inner) as _;
        link.bind(Arc::downgrade(&control));
    }
}

#[async_trait]
impl ConnectionControl for Inner {
    fn known(&self) -> Vec<KnownConnection> {
        self.entries
            .lock()
            .values()
            .map(|entry| KnownConnection {
                name: entry.connection.name().clone(),
                connected: entry.is_connected(),
                account: entry.account.clone(),
            })
            .collect()
    }

    fn linkable(&self) -> Vec<LinkableAccount> {
        self.unlinked()
    }

    async fn link(self: Arc<Self>, account: CatalogueId) -> Result<Linking, String> {
        ConnectionHost { inner: self }.link(account).await
    }

    fn linked_note(&self, account: &CatalogueId) -> String {
        self.known
            .service(account)
            .and_then(|server| server.linked_note.as_ref())
            .map_or_else(String::new, |note| {
                note.get(jarvis_protocol::Lang::En).to_owned()
            })
    }

    async fn add_proposed(self: Arc<Self>, proposed: Proposed) -> Result<Linking, String> {
        let host = ConnectionHost { inner: self };
        let Proposed { name, url } = proposed;
        let connection = match host.record(name, url, None).await {
            Ok(info) => info.connection,
            Err(CommandError::ConnectionExists { .. }) => {
                return Err(
                    "a connection already has this address; the user connects it from Fonctions"
                        .to_owned(),
                );
            }
            Err(err) => {
                tracing::warn!(error = %err, "a proposed connection cannot be recorded");
                return Err("the connection could not be recorded".to_owned());
            }
        };
        match host.sign_in(connection.id()).await {
            Ok(state) => Ok(Linking {
                name: connection.name().clone(),
                state,
            }),
            Err(err) => {
                tracing::warn!(error = %err, "a proposed connection did not start connecting");
                Err(format!(
                    "the {} connection is added but could not connect; the user connects it \
                     from Fonctions",
                    connection.name()
                ))
            }
        }
    }
}
