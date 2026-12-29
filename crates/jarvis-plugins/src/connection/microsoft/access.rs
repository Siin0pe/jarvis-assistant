//! The access token of each Outlook connection, kept in memory alone, and the
//! one lock under which it is refreshed, replaced by a sign-in and forgotten:
//! a refresh under way can never write back a sign-in forgotten meanwhile.

use std::collections::HashMap;
use std::sync::Arc;

use jarvis_protocol::{ConnectionId, ConnectionVault, StoreError};
use parking_lot::Mutex;
use reqwest::Client;
use tokio::sync::OwnedMutexGuard;
use tokio::time::Instant;
use tracing::Instrument;

use super::client::MicrosoftClient;
use super::failure::MicrosoftError;
use super::oauth::{self, Tokens};
use super::tokens;

/// An access token and until when it is used.
struct Cached {
    token: String,
    until: Instant,
}

type Slot = Arc<tokio::sync::Mutex<Option<Cached>>>;

/// The slot of each connection.
#[derive(Default)]
pub(super) struct Slots(Mutex<HashMap<ConnectionId, Slot>>);

/// One connection's way to an access token.
#[derive(Clone)]
pub(super) struct Access {
    id: ConnectionId,
    slot: Slot,
    vault: Arc<dyn ConnectionVault>,
    /// `None` in a build without Microsoft's client, which only forgets.
    client: Option<Arc<MicrosoftClient>>,
    http: Client,
}

impl Access {
    pub(super) fn new(
        slots: &Slots,
        id: &ConnectionId,
        vault: Arc<dyn ConnectionVault>,
        client: Option<Arc<MicrosoftClient>>,
        http: Client,
    ) -> Self {
        // Copies: the map and the access keep their own.
        let slot = Arc::clone(slots.0.lock().entry(id.clone()).or_default());
        Self {
            id: id.clone(),
            slot,
            vault,
            client,
            http,
        }
    }

    /// An access token, refreshed when the kept one is over. The refresh runs
    /// in a task of its own: Microsoft has replaced the refresh token by the
    /// time it answers, so a caller that stops waiting must not lose it.
    pub(super) async fn token(&self) -> Result<String, MicrosoftError> {
        // A copy: the task takes its own handles.
        let access = self.clone();
        tokio::spawn(access.refreshed().in_current_span())
            .await
            .map_err(|err| MicrosoftError::Vault(format!("the refresh stopped: {err}")))?
    }

    async fn refreshed(self) -> Result<String, MicrosoftError> {
        let slot = Arc::clone(&self.slot).lock_owned().await;
        if let Some(cached) = slot.as_ref().filter(|cached| Instant::now() < cached.until) {
            // A copy: the slot keeps the token for the next request.
            return Ok(cached.token.clone());
        }
        let signing = self
            .client
            .as_deref()
            .and_then(|client| client.id.as_deref().map(|id| (client, id)));
        let Some((client, id)) = signing else {
            return Err(MicrosoftError::SignIn);
        };
        let (slot, refresh) = self.on_vault(slot, tokens::load).await?;
        let Some(refresh) = refresh else {
            return Err(MicrosoftError::SignIn);
        };
        let answer = oauth::refresh(client, &self.http, id, refresh).await?;
        self.keep(slot, answer).await
    }

    /// Keeps what a sign-in or a refresh gave, and gives its access token.
    async fn keep(
        &self,
        slot: OwnedMutexGuard<Option<Cached>>,
        answer: Tokens,
    ) -> Result<String, MicrosoftError> {
        let Tokens {
            access,
            refresh,
            lasts,
        } = answer;
        let mut slot = match refresh {
            Some(refresh) => {
                self.on_vault(slot, move |vault, id| tokens::save(vault, id, &refresh))
                    .await?
                    .0
            }
            None => slot,
        };
        let now = Instant::now();
        *slot = Some(Cached {
            // A copy: the caller gets the token, the slot keeps it.
            token: access.clone(),
            until: lasts
                .and_then(|lasts| now.checked_add(lasts))
                .unwrap_or(now),
        });
        Ok(access)
    }

    /// Keeps a new sign-in in place of the previous one.
    pub(super) async fn signed_in(&self, answer: Tokens) -> Result<(), MicrosoftError> {
        if answer.refresh.is_none() {
            return Err(MicrosoftError::Refused(
                "the sign-in gave no refresh token".to_owned(),
            ));
        }
        let slot = Arc::clone(&self.slot).lock_owned().await;
        self.keep(slot, answer).await.map(drop)
    }

    /// Stops using `token`, which Microsoft refused.
    pub(super) async fn discard(&self, token: &str) {
        let mut slot = self.slot.lock().await;
        if slot.as_ref().is_some_and(|cached| cached.token == token) {
            *slot = None;
        }
    }

    /// Erases the sign-in.
    pub(super) async fn forget(&self) -> Result<(), MicrosoftError> {
        let mut slot = Arc::clone(&self.slot).lock_owned().await;
        *slot = None;
        self.on_vault(slot, tokens::clear).await.map(drop)
    }

    /// Runs `work` on the credential store off the async threads, the lock
    /// going with it: a caller that stops waiting never lets another in while
    /// the store is being written.
    async fn on_vault<T: Send + 'static>(
        &self,
        slot: OwnedMutexGuard<Option<Cached>>,
        work: impl FnOnce(&dyn ConnectionVault, &ConnectionId) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<(OwnedMutexGuard<Option<Cached>>, T), MicrosoftError> {
        // Copies: the blocking task takes its own.
        let vault = Arc::clone(&self.vault);
        let id = self.id.clone();
        tokio::task::spawn_blocking(move || work(vault.as_ref(), &id).map(|done| (slot, done)))
            .await
            .map_err(|err| MicrosoftError::Vault(format!("its thread ended: {err}")))?
            .map_err(|err| MicrosoftError::Vault(err.to_string()))
    }
}
