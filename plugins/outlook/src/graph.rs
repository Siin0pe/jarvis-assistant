//! The requests to Microsoft Graph, each with the short token of the call.

use std::time::Duration;

use reqwest::redirect::Policy;
use serde_json::Value;

pub(crate) use reqwest::{Client, RequestBuilder, Response, StatusCode, Url};

/// How long one request to Microsoft may take: 30 s, a tool's time
/// (spec §6.2).
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Why a request gave no answer.
#[derive(Debug, thiserror::Error)]
pub(crate) enum GraphError {
    /// Graph answered this error status. Its body is left out: it may quote
    /// the request.
    #[error("Microsoft Graph answered {0}")]
    Status(StatusCode),
    #[error("Microsoft Graph did not answer")]
    NoAnswer,
}

/// The HTTP client of Microsoft's requests: the system's TLS and proxy, and
/// no redirect, which would carry a token elsewhere.
#[derive(Clone)]
pub(crate) struct Http(Client);

impl Http {
    /// A client bounded by [`REQUEST_TIMEOUT`], requiring HTTPS unless
    /// `https_only` is false (a test's local address).
    pub(crate) fn new(https_only: bool) -> Result<Self, String> {
        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::none())
            .https_only(https_only)
            .build()
            .map_err(|err| format!("the HTTP client cannot be built: {err}"))?;
        Ok(Self(client))
    }

    pub(crate) fn client(&self) -> &Client {
        &self.0
    }
}

/// Microsoft Graph for one call and one account's short token.
pub(crate) struct Graph {
    base: Url,
    http: Http,
    token: String,
}

impl Graph {
    pub(crate) fn new(base: Url, http: Http, token: String) -> Self {
        Self { base, http, token }
    }

    /// The address of `segments` under Graph's base, each one escaped: an id
    /// can never become a path.
    pub(crate) fn address(&self, segments: &[&str]) -> Option<Url> {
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
    pub(crate) async fn send(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Value, GraphError> {
        self.request(build)
            .await?
            .json()
            .await
            .map_err(|_quotes_the_answer| GraphError::NoAnswer)
    }

    /// The successful answer to the request `build` makes.
    pub(crate) async fn request(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Response, GraphError> {
        let http = self.http.client();
        let response = build(http)
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|_names_the_address| GraphError::NoAnswer)?;
        let status = response.status();
        if !status.is_success() {
            return Err(GraphError::Status(status));
        }
        Ok(response)
    }

    /// Sends a change built by `build`, bounded by `limit` so the model reads
    /// that it may have been made before the core gives up on the tool.
    pub(crate) async fn change(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
        limit: Duration,
    ) -> Result<Response, GraphError> {
        tokio::time::timeout(limit, self.request(build))
            .await
            .unwrap_or(Err(GraphError::NoAnswer))
    }
}
