//! rmcp's credential store over the protocol's [`ConnectionVault`]: a
//! connection's tokens in the system credential store, as JSON.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{ConnectionId, ConnectionSecret, ConnectionVault, StoreError};
use rmcp::transport::auth::{AuthError, CredentialStore, StoredCredentials};
use serde_json::Value;

/// One connection's tokens in the vault.
pub(super) struct VaultCredentials {
    vault: Arc<dyn ConnectionVault>,
    id: ConnectionId,
}

impl VaultCredentials {
    /// The tokens of `id` in `vault`.
    pub(super) fn new(vault: Arc<dyn ConnectionVault>, id: ConnectionId) -> Self {
        Self { vault, id }
    }

    /// Runs `work` on the vault off the async threads: the credential store
    /// may wait on the system.
    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(
            &dyn ConnectionVault,
            &ConnectionId,
            &ConnectionSecret,
        ) -> Result<T, StoreError>
        + Send
        + 'static,
    ) -> Result<T, AuthError> {
        let vault = Arc::clone(&self.vault);
        // Copies: the blocking task takes its own.
        let id = self.id.clone();
        let secret = ConnectionSecret::OAuth;
        match tokio::task::spawn_blocking(move || work(vault.as_ref(), &id, &secret)).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(err)) => Err(AuthError::CredentialStoreError(err.to_string())),
            Err(err) => Err(AuthError::CredentialStoreError(format!(
                "the credential store's thread ended: {err}"
            ))),
        }
    }
}

/// What is kept of `credentials`: everything rmcp reads back, within the
/// Windows Credential Manager's 2,560 bytes, 1,280 characters in UTF-16.
/// Left out: the OIDC `id_token` an authorization server may add, which
/// Jarvis never reads, and the response's `scope`, which `granted_scopes`
/// already holds.
pub(super) fn kept(credentials: &StoredCredentials) -> Result<String, AuthError> {
    let mut value = serde_json::to_value(credentials).map_err(|err| {
        AuthError::CredentialStoreError(format!("the tokens cannot be written: {err}"))
    })?;
    if let Some(Value::Object(response)) = value.get_mut("token_response") {
        response.remove("id_token");
        response.remove("scope");
    }
    Ok(value.to_string())
}

/// The credentials kept in `text`. A value Jarvis cannot read is an error,
/// named by its kind and place only: serde's message may quote a token.
pub(super) fn read(text: &str) -> Result<StoredCredentials, AuthError> {
    serde_json::from_str(text).map_err(|err| {
        AuthError::CredentialStoreError(format!(
            "the kept tokens cannot be read ({:?} at line {}, column {})",
            err.classify(),
            err.line(),
            err.column()
        ))
    })
}

#[async_trait]
impl CredentialStore for VaultCredentials {
    async fn load(&self) -> Result<Option<StoredCredentials>, AuthError> {
        match self
            .blocking(|vault, id, secret| vault.load(id, secret))
            .await?
        {
            Some(text) => read(&text).map(Some),
            None => Ok(None),
        }
    }

    async fn save(&self, credentials: StoredCredentials) -> Result<(), AuthError> {
        let text = kept(&credentials)?;
        self.blocking(move |vault, id, secret| vault.save(id, secret, &text))
            .await
    }

    async fn clear(&self) -> Result<(), AuthError> {
        self.blocking(|vault, id, secret| vault.clear(id, secret))
            .await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{AuthError, StoredCredentials, kept, read};

    #[test]
    fn keeps_what_rmcp_reads_back_without_the_id_token() {
        let credentials: StoredCredentials = serde_json::from_value(json!({
            "client_id": "https://example.com/client.json",
            "token_response": {
                "access_token": "at",
                "token_type": "bearer",
                "refresh_token": "rt",
                "id_token": "a.long.jwt",
                "scope": "calendar.said.twice",
            },
            "granted_scopes": ["calendar"],
            "token_received_at": 1,
            "issuer": "https://auth.example",
        }))
        .unwrap();
        let text = kept(&credentials).unwrap();
        assert!(!text.contains("a.long.jwt"));
        assert!(!text.contains("calendar.said.twice"));
        let back = read(&text).unwrap();
        assert_eq!(back.client_id, "https://example.com/client.json");
        assert_eq!(back.granted_scopes, ["calendar"]);
        assert!(back.token_response.is_some());
    }

    #[test]
    fn an_unreadable_value_is_an_error_that_quotes_nothing() {
        let Err(AuthError::CredentialStoreError(reason)) = read("{\"client_id\": \"secret-token\"")
        else {
            panic!("an unreadable value was read");
        };
        assert!(!reason.contains("secret-token"), "{reason}");
    }
}
