//! The requests to Microsoft Graph, each with the connection's access token.

use reqwest::{Client, RequestBuilder, Response, StatusCode, Url};
use serde_json::Value;

use super::access::Access;
use super::failure::MicrosoftError;

/// Why a request gave no answer.
#[derive(Debug, thiserror::Error)]
pub(super) enum GraphError {
    #[error(transparent)]
    Account(#[from] MicrosoftError),
    /// Graph answered this error status. Its body is left out: it may quote
    /// the request.
    #[error("Microsoft Graph answered {0}")]
    Status(StatusCode),
    #[error("Microsoft Graph did not answer")]
    NoAnswer,
}

/// Microsoft Graph for one connection.
pub(super) struct Graph {
    base: Url,
    http: Client,
    access: Access,
}

impl Graph {
    pub(super) fn new(base: Url, http: Client, access: Access) -> Self {
        Self { base, http, access }
    }

    /// The address of `segments` under Graph's base, each one escaped: an id
    /// can never become a path.
    pub(super) fn address(&self, segments: &[&str]) -> Option<Url> {
        if segments
            .iter()
            .any(|segment| matches!(*segment, "" | "." | ".."))
        {
            return None;
        }
        // A copy: each request has its own address.
        let mut url = self.base.clone();
        url.path_segments_mut()
            .ok()?
            .pop_if_empty()
            .extend(segments);
        Some(url)
    }

    /// The JSON answer of the request `build` makes.
    pub(super) async fn send(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Value, GraphError> {
        self.request(build)
            .await?
            .json()
            .await
            .map_err(|_quotes_the_answer| GraphError::NoAnswer)
    }

    /// The successful answer to the request `build` makes. A token Graph
    /// refuses is renewed once: a refused request did nothing.
    pub(super) async fn request(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Response, GraphError> {
        let mut renewed = false;
        loop {
            let token = self.access.token().await?;
            let response = build(&self.http)
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|_names_the_address| GraphError::NoAnswer)?;
            let status = response.status();
            if status == StatusCode::UNAUTHORIZED && !renewed {
                self.access.discard(&token).await;
                renewed = true;
                continue;
            }
            if !status.is_success() {
                return Err(GraphError::Status(status));
            }
            return Ok(response);
        }
    }
}
