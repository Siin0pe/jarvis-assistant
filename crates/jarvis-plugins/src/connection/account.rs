//! The address of the account a server registered by hand is signed in to,
//! read from the provider's own API: MCP has no request for it, and without
//! it the model cannot write to the user themself.

use std::time::Duration;

use jarvis_protocol::AccountAddress;
use reqwest::{Client, Url};
use serde_json::Value;

/// How long the provider may take: the connection waits for it, and goes on
/// without the address after.
const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(5);

/// Where a provider gives the address of the account signed in to, with the
/// rights the connection already has.
#[derive(Debug, Clone)]
pub struct AccountLookup {
    /// The address to `GET` with the access token.
    pub url: Url,
    /// Where the account's address is in the JSON answer, a JSON pointer.
    pub pointer: &'static str,
}

impl AccountLookup {
    /// The account's address; `None` when it cannot be read, which the log
    /// says without the answer.
    pub(super) async fn read(&self, http: &Client, token: &str) -> Option<AccountAddress> {
        match self.ask(http, token).await {
            Ok(answer) => {
                let address = answer
                    .pointer(self.pointer)
                    .and_then(Value::as_str)
                    .and_then(AccountAddress::parse);
                if address.is_none() {
                    tracing::warn!("the account's provider gives no address");
                }
                address
            }
            Err(err) => {
                tracing::warn!(error = %err.without_url(), "the account's address cannot be read");
                None
            }
        }
    }

    async fn ask(&self, http: &Client, token: &str) -> Result<Value, reqwest::Error> {
        http.get(self.url.clone())
            .bearer_auth(token)
            .timeout(ACCOUNT_TIMEOUT)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
}
