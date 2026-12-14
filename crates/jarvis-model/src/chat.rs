//! [`LlamaClient`]: chat requests to llama-server's OpenAI-compatible
//! `/v1/chat/completions`, streamed (spec §6.2), and [`LocalModel`],
//! the [`ChatModel`] the agent loop uses.

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    AnswerStream, ChatError, ChatModel, ChatRequest, ModelEndpoint, ModelServer,
};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, StatusCode};

mod stream;
mod wire;

pub use stream::ChatStream;

/// Sends chat requests to llama-server.
#[derive(Debug, Clone)]
pub struct LlamaClient {
    client: Client,
}

impl LlamaClient {
    /// A client for a server on 127.0.0.1.
    ///
    /// # Errors
    ///
    /// [`ChatError::Connection`] when the HTTP client cannot be built.
    pub fn new() -> Result<Self, ChatError> {
        // 127.0.0.1 only: never through a system proxy.
        let client = Client::builder()
            .no_proxy()
            .build()
            .map_err(|err| ChatError::Connection(err.to_string()))?;
        Ok(Self { client })
    }

    /// Sends `request` to the server at `endpoint` and returns its answer as
    /// a stream. Dropping the stream closes the request: that is how a turn
    /// is interrupted.
    ///
    /// # Errors
    ///
    /// [`ChatError::Connection`] when the server cannot be reached,
    /// [`ChatError::Unauthorized`] when it refuses the key,
    /// [`ChatError::ContextFull`] when the request does not fit the context,
    /// and [`ChatError::Status`] for any other error status.
    pub async fn chat(
        &self,
        endpoint: &ModelEndpoint,
        request: &ChatRequest,
    ) -> Result<ChatStream, ChatError> {
        let mut builder = self
            .client
            .post(format!("{}/v1/chat/completions", endpoint.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(wire::request_body(request).to_string());
        if let Some(key) = &endpoint.api_key {
            builder = builder.bearer_auth(key);
        }
        let response = builder
            .send()
            .await
            .map_err(|err| ChatError::Connection(err.to_string()))?;
        match response.status() {
            StatusCode::OK => Ok(ChatStream::new(response)),
            StatusCode::UNAUTHORIZED => Err(ChatError::Unauthorized),
            status => Err(match response.text().await {
                Ok(body) => status_error(status.as_u16(), body),
                Err(err) => ChatError::Status {
                    status: status.as_u16(),
                    message: format!("unreadable error body: {err}"),
                },
            }),
        }
    }
}

/// The error an answer of status `status` and body `body` says: a request
/// past the context when llama-server names it so, the status and the
/// server's message otherwise (the whole body when it is not the OpenAI
/// error body).
fn status_error(status: u16, body: String) -> ChatError {
    match serde_json::from_str::<wire::ErrorBody>(&body) {
        Ok(error) if error.error.kind.as_deref() == Some(wire::CONTEXT_FULL) => {
            ChatError::ContextFull(error.error.message)
        }
        Ok(error) => ChatError::Status {
            status,
            message: error.error.message,
        },
        Err(_not_the_error_body) => ChatError::Status {
            status,
            message: body,
        },
    }
}

/// The local model for the agent loop: llama-server through
/// [`LlamaClient`], at the address and key its [`ModelServer`] gives while it
/// is ready.
#[derive(Clone)]
pub struct LocalModel {
    client: LlamaClient,
    server: Arc<dyn ModelServer>,
}

impl fmt::Debug for LocalModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalModel")
            .field("client", &self.client)
            .finish_non_exhaustive()
    }
}

impl LocalModel {
    /// The model served by `server`.
    pub fn new(client: LlamaClient, server: Arc<dyn ModelServer>) -> Self {
        Self { client, server }
    }
}

#[async_trait]
impl ChatModel for LocalModel {
    async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        let endpoint = self
            .server
            .endpoint()
            .await
            .ok_or_else(|| ChatError::Connection("the model server is not ready".to_owned()))?;
        let stream = self.client.chat(&endpoint, request).await?;
        Ok(Box::new(stream))
    }
}
