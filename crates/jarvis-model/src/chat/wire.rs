//! The JSON of llama-server's OpenAI-compatible `/v1/chat/completions`.
//!
//! Requests follow the OpenAI chat format plus llama-server's
//! `chat_template_kwargs` ([server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md)).
//! Stream chunks are read with only the fields Jarvis uses: unknown fields
//! are ignored on purpose, because the server adds its own (`timings`,
//! `id`, `created`…). The model's own output (text, tool arguments) stays in
//! strings, checked later by the agent loop (ADR-0239).

use jarvis_protocol::{
    ChatError, ChatMessage, ChatRequest, RequestedToolCall, Sampling, Thinking, ToolContent,
    ToolSpec, link_line,
};
use serde::Deserialize;
use serde_json::{Value, json};

/// The request body, its words drawn by `sampling`: the request's own, or what
/// its model's author advises.
pub(super) fn request_body(request: &ChatRequest, sampling: Sampling) -> Value {
    request_body_with_choices(request, sampling, None)
}

/// The request body with `response_format` constraining the answer to a
/// JSON object whose `intent` is one of `choices`.
pub(super) fn request_body_choices(request: &ChatRequest, choices: &[&str]) -> Value {
    request_body_with_choices(request, request.sampling, Some(choices))
}

fn request_body_with_choices(
    request: &ChatRequest,
    sampling: Sampling,
    choices: Option<&[&str]>,
) -> Value {
    let mut body = json!({
        "model": request.model,
        "messages": messages(&request.messages),
        "stream": true,
        "stream_options": { "include_usage": true },
        // llama-server's own field: its `timings` on every chunk, not only
        // the last one, for the speed shown while it writes.
        "timings_per_token": true,
        // llama-server's own field: a payload after each batch of a long
        // prompt it reads, so that reading is told apart from being frozen.
        "return_progress": true,
        "chat_template_kwargs": { "enable_thinking": request.thinking != Thinking::Off },
    });
    match sampling {
        Sampling::Server => {}
        Sampling::Advised(values) => {
            body["temperature"] = values.temperature.into();
            body["top_p"] = values.top_p.into();
            body["top_k"] = values.top_k.into();
            body["min_p"] = values.min_p.into();
            body["presence_penalty"] = values.presence_penalty.into();
        }
        Sampling::MostLikely => body["temperature"] = Value::from(0),
    }
    if !request.tools.is_empty() {
        body["tools"] = request.tools.iter().map(tool).collect();
        // The tool calls of one answer form one plan (ADR-0239).
        body["parallel_tool_calls"] = Value::Bool(true);
    }
    if let Some(choices) = choices {
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": {
                "name": "spoken_intent",
                "strict": true,
                "schema": {
                    "type": "object",
                    "properties": {
                        "intent": { "type": "string", "enum": choices },
                    },
                    "required": ["intent"],
                    "additionalProperties": false,
                },
            },
        });
    }
    body
}

/// The conversation as sent. The context of a request opens the user's
/// message that follows it, as a part of its own: in a message of the
/// assistant the model read it as its own words, and templates refuse a system
/// message that is not first.
fn messages(messages: &[ChatMessage]) -> Vec<Value> {
    let mut sent = Vec::with_capacity(messages.len());
    let mut content = Vec::new();
    for message in messages {
        let value = match message {
            // The line break keeps the user's words out of the block.
            ChatMessage::Context(text) => {
                content.push(json!({ "type": "text", "text": format!("{text}\n") }));
                continue;
            }
            ChatMessage::User(parts) => {
                content.extend(parts.iter().map(content_part));
                sent.push(user(std::mem::take(&mut content)));
                continue;
            }
            ChatMessage::System(text) => json!({ "role": "system", "content": text }),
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
        };
        // A context no user's message follows still goes as the user's side.
        if !content.is_empty() {
            sent.push(user(std::mem::take(&mut content)));
        }
        sent.push(value);
    }
    if !content.is_empty() {
        sent.push(user(content));
    }
    sent
}

fn user(content: Vec<Value>) -> Value {
    let mut value = json!({ "role": "user" });
    value["content"] = Value::Array(content);
    value
}

fn content_part(part: &ToolContent) -> Value {
    match part {
        ToolContent::Text { text } => json!({ "type": "text", "text": text }),
        ToolContent::Image { mime_type, data } => json!({
            "type": "image_url",
            "image_url": { "url": format!("data:{mime_type};base64,{data}") },
        }),
        ToolContent::ResourceLink {
            uri, name, title, ..
        } => json!({ "type": "text", "text": link_line(uri, name, title.as_deref()) }),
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
    /// An error after the answer started: llama-server sends it as a last
    /// payload, the HTTP status being already 200.
    pub(super) error: Option<ErrorDetail>,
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
    /// The HTTP status of the error, also given inside a stream.
    pub(super) code: Option<u16>,
    pub(super) message: String,
    /// llama-server's kind of error, such as `exceed_context_size_error`.
    #[serde(rename = "type", default)]
    pub(super) kind: Option<String>,
}

impl ErrorDetail {
    /// The error it says, for an answer of status `status`: a request past
    /// the context when llama-server says so, the status and its message
    /// otherwise.
    pub(super) fn into_chat_error(self, status: u16) -> ChatError {
        if self.kind.as_deref() == Some(CONTEXT_FULL) || self.message == CONTEXT_FULL_DECODING {
            ChatError::ContextFull(self.message)
        } else {
            ChatError::Status {
                status,
                message: self.message,
            }
        }
    }
}

/// llama-server's kind of error for a request past the context (its
/// `ERROR_TYPE_EXCEED_CONTEXT_SIZE`, an HTTP 400).
const CONTEXT_FULL: &str = "exceed_context_size_error";

/// llama-server's message when the context fills while it decodes, sent as a
/// plain `server_error` (b13551, `tools/server/server-context.cpp`).
const CONTEXT_FULL_DECODING: &str = "Context size has been exceeded.";

#[cfg(test)]
mod tests {
    #[test]
    fn a_link_is_sent_as_text() {
        let part = jarvis_protocol::ToolContent::ResourceLink {
            uri: "https://a.example".to_owned(),
            name: "a".to_owned(),
            title: None,
            description: None,
            mime_type: None,
        };
        assert_eq!(
            super::content_part(&part),
            serde_json::json!({ "type": "text", "text": "a <https://a.example>" })
        );
    }

    use jarvis_protocol::SamplingValues;

    use super::{
        ChatMessage, ChatRequest, Sampling, Thinking, Timings, ToolContent, ToolSpec, json,
        request_body,
    };

    fn request(tools: Vec<ToolSpec>) -> ChatRequest {
        ChatRequest {
            model: "local".into(),
            messages: vec![ChatMessage::System("Tu es Jarvis.".into())],
            tools,
            thinking: Thinking::Off,
            sampling: Sampling::Server,
        }
    }

    #[test]
    fn a_choice_request_constrains_the_intent() {
        let body = super::request_body_choices(&request(Vec::new()), &["stop", "pause"]);
        assert_eq!(
            body["response_format"]["json_schema"]["schema"]["properties"]["intent"]["enum"],
            json!(["stop", "pause"])
        );
        assert_eq!(
            body["response_format"]["json_schema"]["schema"]["additionalProperties"],
            false
        );
        assert!(
            request_body(&request(Vec::new()), Sampling::Server)
                .get("response_format")
                .is_none()
        );
    }

    #[test]
    fn advised_values_are_sent_and_the_servers_own_are_left_out() {
        let values = SamplingValues {
            temperature: 0.7,
            top_p: 0.8,
            top_k: 20,
            min_p: 0.0,
            presence_penalty: 1.5,
        };
        let request = request(Vec::new());
        let advised = request_body(&request, Sampling::Advised(values));
        let left = request_body(&request, Sampling::Server);
        for (field, value) in [
            ("temperature", json!(0.7)),
            ("top_p", json!(0.8)),
            ("top_k", json!(20)),
            ("min_p", json!(0.0)),
            ("presence_penalty", json!(1.5)),
        ] {
            assert_eq!(advised[field], value, "{field}");
            assert!(left.get(field).is_none(), "{field}");
        }
    }

    #[test]
    fn a_request_without_tools_sends_neither_tools_nor_parallel_calls() {
        let body = request_body(&request(Vec::new()), Sampling::Server);
        assert!(body.get("tools").is_none());
        assert!(body.get("parallel_tool_calls").is_none());
    }

    #[test]
    fn an_assistant_message_without_calls_has_no_tool_calls() {
        let mut request = request(Vec::new());
        request.messages.push(ChatMessage::Assistant {
            text: "Bonjour".into(),
            tool_calls: Vec::new(),
        });
        let body = request_body(&request, Sampling::Server);
        assert_eq!(
            body["messages"][1],
            json!({ "role": "assistant", "content": "Bonjour" })
        );
    }

    #[test]
    fn a_context_opens_the_users_message_and_never_speaks_for_the_assistant() {
        let mut request = request(Vec::new());
        request.messages = vec![
            ChatMessage::Context("[note]".into()),
            ChatMessage::User(vec![ToolContent::Text {
                text: "Bonjour".into(),
            }]),
        ];
        assert_eq!(
            request_body(&request, Sampling::Server)["messages"],
            json!([{ "role": "user", "content": [
                { "type": "text", "text": "[note]\n" },
                { "type": "text", "text": "Bonjour" },
            ] }])
        );
    }

    #[test]
    fn a_context_with_no_users_message_after_it_goes_on_the_users_side() {
        let mut request = request(Vec::new());
        request.messages = vec![
            ChatMessage::Context("[first]".into()),
            ChatMessage::System("system".into()),
            ChatMessage::Context("[last]".into()),
        ];
        let note =
            |text: &str| json!({ "role": "user", "content": [{ "type": "text", "text": text }] });
        assert_eq!(
            request_body(&request, Sampling::Server)["messages"],
            json!([
                note("[first]\n"),
                { "role": "system", "content": "system" },
                note("[last]\n"),
            ])
        );
    }

    #[test]
    fn a_speed_is_kept_only_when_it_is_finite_and_above_zero() {
        let speed = |value: f64| {
            Timings {
                predicted_per_second: Some(value),
            }
            .speed()
        };
        assert_eq!(speed(42.5), Some(42.5));
        assert_eq!(speed(0.0), None, "llama-server's first token has no speed");
        assert_eq!(speed(-3.0), None);
        assert_eq!(speed(f64::NAN), None);
        assert_eq!(speed(f64::INFINITY), None);
        assert_eq!(speed(f64::NEG_INFINITY), None);
    }
}
