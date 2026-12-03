//! [`LlamaClient`]: chat requests to llama-server's OpenAI-compatible
//! `/v1/chat/completions`, streamed (spec §6.2, JAR-44).

use jarvis_protocol::{ModelEndpoint, ToolContent, ToolSpec};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, StatusCode};

mod sse;
mod stream;
mod wire;

pub use stream::ChatStream;

/// One message of the conversation sent to the model.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatMessage {
    /// The system prompt.
    System(String),
    /// What the user said or typed, with images (screen captures, EF-09).
    User(Vec<ToolContent>),
    /// A previous answer of the model, with the tool calls it asked for.
    Assistant {
        /// Its text.
        text: String,
        /// The tool calls it asked for.
        tool_calls: Vec<RequestedToolCall>,
    },
    /// The result of one tool call, as text.
    Tool {
        /// The call it answers ([`RequestedToolCall::id`]).
        call_id: String,
        /// The result.
        text: String,
    },
}

/// A chat request.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatRequest {
    /// Model name sent to the server (llama-server serves one model).
    pub model: String,
    /// The conversation, oldest first.
    pub messages: Vec<ChatMessage>,
    /// The tools the model may call. When there are some, several calls per
    /// answer are allowed: they form one plan (ADR-0010).
    pub tools: Vec<ToolSpec>,
    /// Thinking mode (spec §6.2: off by default, for voice latency).
    pub thinking: bool,
}

/// A tool call the model asked for.
///
/// `arguments` is the raw JSON text the model wrote, unchecked: the agent
/// loop parses it and asks the model again when it is malformed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestedToolCall {
    /// Call id, from the server or made up when it sent none.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// Arguments, raw JSON text.
    pub arguments: String,
}

/// Why the model stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinishReason {
    /// The answer is complete.
    Stop,
    /// It asked for tool calls.
    ToolCalls,
    /// It hit the token limit.
    Length,
    /// Another reason, as sent by the server.
    Other(String),
}

/// What a chat stream yields.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    /// Answer text.
    Text(String),
    /// Thinking text (`reasoning_content`), when thinking is on.
    Reasoning(String),
    /// The end of the answer: always the last event.
    Finished(ChatFinish),
}

/// How an answer ended.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatFinish {
    /// Why the model stopped.
    pub reason: FinishReason,
    /// The tool calls it asked for, in order.
    pub tool_calls: Vec<RequestedToolCall>,
    /// Token counts, when the server sent them.
    pub usage: Option<jarvis_protocol::TokenUsage>,
}

/// Errors of a chat request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChatError {
    /// The request could not be sent or the connection broke.
    #[error("cannot reach llama-server: {0}")]
    Connection(String),
    /// The server refused the API key (401).
    #[error("llama-server refused the api key")]
    Unauthorized,
    /// The server answered with another error status.
    #[error("llama-server answered {status}: {message}")]
    Status {
        /// HTTP status code.
        status: u16,
        /// The server's message.
        message: String,
    },
    /// The stream could not be read.
    #[error("unreadable answer from llama-server: {0}")]
    Protocol(String),
}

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
    /// [`ChatError::Unauthorized`] when it refuses the key, and
    /// [`ChatError::Status`] for any other error status.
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
            status => {
                let message = match response.text().await {
                    Ok(body) => serde_json::from_str::<wire::ErrorBody>(&body)
                        .map_or(body, |error| error.error.message),
                    Err(err) => format!("unreadable error body: {err}"),
                };
                Err(ChatError::Status {
                    status: status.as_u16(),
                    message,
                })
            }
        }
    }
}
