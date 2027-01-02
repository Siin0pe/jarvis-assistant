//! Chat with the language model: what the agent loop sends and what it gets
//! back (spec §6.2), through the [`ChatModel`](crate::traits::ChatModel)
//! trait. `jarvis-model` implements it for llama-server.
//!
//! These types stay inside the core process, between the agent loop and the
//! model client: they are not serialized and not exported to the HUD.

use crate::tool::{ToolContent, ToolSpec};

/// Token counts of a turn, for telemetry (EF-13).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TokenUsage {
    /// Tokens of the last request (prompt and history): context used.
    pub prompt_tokens: u32,
    /// Tokens generated during the turn.
    pub completion_tokens: u32,
    /// Generation speed of the last model answer.
    pub tokens_per_second: Option<f32>,
}

/// One message of the conversation sent to the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatMessage {
    /// The system prompt.
    System(String),
    /// What Jarvis tells of the request that follows, for it alone (the time,
    /// what the memory recalled): never the user's words, though a model
    /// server may be sent it at the head of their message.
    Context(String),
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
    /// answer are allowed: they form one plan (ADR-0239).
    pub tools: Vec<ToolSpec>,
    /// Thinking mode (spec §6.2: off by default, for voice latency).
    pub thinking: Thinking,
    /// How the words of the answer are chosen.
    pub sampling: Sampling,
}

/// How the model chooses each word of its answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sampling {
    /// As its author advises for a model of the catalogue, and as the server
    /// does for any other, with some chance.
    Server,
    /// With these values.
    Advised(SamplingValues),
    /// Always the most likely one, for an answer the core reads itself.
    MostLikely,
}

/// How much chance has its part in each word, in the fields of llama-server.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplingValues {
    /// How much chance: 0 is none.
    pub temperature: f64,
    /// The likeliest words kept, by the sum of their chances.
    pub top_p: f64,
    /// The likeliest words kept, by their number.
    pub top_k: u32,
    /// The least chance of a word kept, as a part of the likeliest one's.
    pub min_p: f64,
    /// What a word already written loses.
    pub presence_penalty: f64,
}

/// Whether the model thinks before it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thinking {
    /// It answers at once (the default, for voice latency).
    Off,
    /// It thinks as long as it needs (the user's « mode réflexion »).
    Unlimited,
}

impl Thinking {
    /// Thinking on, unlimited, or off, as the user's setting says.
    #[must_use]
    pub fn from_setting(on: bool) -> Self {
        if on { Self::Unlimited } else { Self::Off }
    }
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

/// What a streamed answer yields.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    /// Answer text.
    Text(String),
    /// Thinking text, when thinking is on.
    Reasoning(String),
    /// The generation speed so far, in tokens per second, when the server
    /// times the answer while it writes it; given when its whole number
    /// changes. Never zero.
    Speed(f32),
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
    pub usage: Option<TokenUsage>,
}

/// Errors of a chat request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChatError {
    /// The model cannot be reached: server not ready, connection lost.
    #[error("cannot reach the model: {0}")]
    Connection(String),
    /// The model server refused the API key.
    #[error("the model server refused the api key")]
    Unauthorized,
    /// The request does not fit the model's context, with the server's
    /// message: it refused the request (llama-server's
    /// `exceed_context_size_error`), or the context filled during the answer,
    /// maybe after part of it was streamed.
    #[error("the request does not fit the model's context: {0}")]
    ContextFull(String),
    /// The model server answered with another error status.
    #[error("the model server answered {status}: {message}")]
    Status {
        /// HTTP status code.
        status: u16,
        /// The server's message.
        message: String,
    },
    /// The answer could not be read.
    #[error("unreadable answer from the model: {0}")]
    Protocol(String),
}

#[cfg(test)]
mod tests {
    use super::ChatError;

    #[test]
    fn a_chat_error_says_what_went_wrong() {
        assert_eq!(
            ChatError::Connection("timeout".into()).to_string(),
            "cannot reach the model: timeout"
        );
        assert_eq!(
            ChatError::Unauthorized.to_string(),
            "the model server refused the api key"
        );
        assert_eq!(
            ChatError::Status {
                status: 500,
                message: "boom".into()
            }
            .to_string(),
            "the model server answered 500: boom"
        );
        assert_eq!(
            ChatError::Protocol("bad json".into()).to_string(),
            "unreadable answer from the model: bad json"
        );
    }
}
