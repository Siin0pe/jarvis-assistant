//! The JSON of llama-server's OpenAI-compatible `/v1/chat/completions`.
//!
//! Requests follow the OpenAI chat format plus llama-server's
//! `chat_template_kwargs` ([server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md)).
//! Stream chunks are read with only the fields Jarvis uses: unknown fields
//! are ignored on purpose, because the server adds its own (`timings`,
//! `id`, `created`…). The model's own output (text, tool arguments) stays in
//! strings, checked later by the agent loop (ADR-0007).

use jarvis_protocol::{ChatMessage, ChatRequest, RequestedToolCall, ToolContent, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

/// The request body.
pub(super) fn request_body(request: &ChatRequest) -> Value {
    let mut body = json!({
        "model": request.model,
        "messages": request.messages.iter().map(message).collect::<Vec<_>>(),
        "stream": true,
        "stream_options": { "include_usage": true },
        // llama-server's own field: its `timings` on every chunk, not only
        // the last one, for the speed shown while it writes.
        "timings_per_token": true,
        "chat_template_kwargs": { "enable_thinking": request.thinking },
    });
    if !request.tools.is_empty() {
        body["tools"] = request.tools.iter().map(tool).collect();
        // The tool calls of one answer form one plan (ADR-0010).
        body["parallel_tool_calls"] = Value::Bool(true);
    }
    body
}

fn message(message: &ChatMessage) -> Value {
    match message {
        ChatMessage::System(text) => json!({ "role": "system", "content": text }),
        ChatMessage::User(parts) => json!({
            "role": "user",
            "content": parts.iter().map(content_part).collect::<Vec<_>>(),
        }),
        ChatMessage::Assistant { text, tool_calls } => {
            let mut value = json!({ "role": "assistant", "content": text });
            if !tool_calls.is_empty() {
                value["tool_calls"] = tool_calls.iter().map(tool_call).collect();
            }
            value
        }
        ChatMessage::Tool { call_id, text } => {
            json!({ "role": "tool", "tool_call_id": call_id, "content": text })
        }
    }
}

fn content_part(part: &ToolContent) -> Value {
    match part {
        ToolContent::Text { text } => json!({ "type": "text", "text": text }),
        ToolContent::Image { mime_type, data } => json!({
            "type": "image_url",
            "image_url": { "url": format!("data:{mime_type};base64,{data}") },
        }),
    }
}

fn tool(spec: &ToolSpec) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": spec.name,
            "description": spec.description,
            "parameters": spec.input_schema,
        },
    })
}

fn tool_call(call: &RequestedToolCall) -> Value {
    json!({
        "id": call.id,
        "type": "function",
        "function": { "name": call.name, "arguments": call.arguments },
    })
}

/// One `data:` payload of the stream.
#[derive(Debug, Deserialize)]
pub(super) struct Chunk {
    #[serde(default)]
    pub(super) choices: Vec<Choice>,
    pub(super) usage: Option<Usage>,
    pub(super) timings: Option<Timings>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Choice {
    #[serde(default)]
    pub(super) delta: Delta,
    pub(super) finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Delta {
    pub(super) content: Option<String>,
    pub(super) reasoning_content: Option<String>,
    #[serde(default)]
    pub(super) tool_calls: Vec<ToolCallDelta>,
}

/// A piece of a tool call: its `index` says which call it continues.
#[derive(Debug, Deserialize)]
pub(super) struct ToolCallDelta {
    pub(super) index: usize,
    pub(super) id: Option<String>,
    pub(super) function: Option<FunctionDelta>,
}

#[derive(Debug, Deserialize)]
pub(super) struct FunctionDelta {
    pub(super) name: Option<String>,
    pub(super) arguments: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct Usage {
    pub(super) prompt_tokens: u32,
    pub(super) completion_tokens: u32,
}

/// llama-server's own speed figures.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(super) struct Timings {
    pub(super) predicted_per_second: Option<f64>,
}

impl Timings {
    /// The generation speed, when the server measured one: it sends 0 for
    /// the first token, which it gets with the prompt (`n_gen_tps` in
    /// llama.cpp's `tools/server/server-common.h`), and 0 is not a speed.
    pub(super) fn speed(self) -> Option<f32> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a speed shown in the HUD needs no f64 precision"
        )]
        self.predicted_per_second
            .map(|speed| speed as f32)
            .filter(|speed| speed.is_finite() && *speed > 0.0)
    }
}

/// The OpenAI error body: `{"error": {"code", "message", "type"}}`.
#[derive(Debug, Deserialize)]
pub(super) struct ErrorBody {
    pub(super) error: ErrorDetail,
}

#[derive(Debug, Deserialize)]
pub(super) struct ErrorDetail {
    pub(super) message: String,
}
