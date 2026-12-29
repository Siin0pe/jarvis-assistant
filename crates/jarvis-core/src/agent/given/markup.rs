//! The model's own markup in the arguments of a call. Qwen3.5-9B sometimes
//! goes on inside a text it writes: the body of a mail held `</think>`, its
//! answer to the user, then the start of another call (JAR-493). The call is
//! malformed: run, it would write or send all of it.

use jarvis_protocol::{ChatMessage, ToolCall, ToolContent};
use serde_json::Value;

/// What Qwen's chat template writes around a reasoning, a call and a turn.
const MARKUP: [&str; 7] = [
    "<think>",
    "</think>",
    "<tool_call>",
    "</tool_call>",
    "<function=",
    "<|im_start|>",
    "<|im_end|>",
];

/// Whether an argument of `call` holds markup that no message gives. One the
/// user wrote or a tool read is a text about it: a file of code, say.
pub(super) fn leaked(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    MARKUP.iter().any(|markup| {
        holds(&call.arguments, markup) && !messages.iter().any(|message| gives(message, markup))
    })
}

/// Whether a text of `value`, at any depth, holds `markup`.
fn holds(value: &Value, markup: &str) -> bool {
    match value {
        Value::String(text) => text.contains(markup),
        Value::Array(items) => items.iter().any(|item| holds(item, markup)),
        Value::Object(fields) => fields.values().any(|field| holds(field, markup)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Whether `message`, from the user or a tool, holds `markup`.
fn gives(message: &ChatMessage, markup: &str) -> bool {
    match message {
        ChatMessage::User(parts) => parts.iter().any(|part| match part {
            ToolContent::Text { text } => text.contains(markup),
            ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
        }),
        ChatMessage::Tool { text, .. } => text.contains(markup),
        ChatMessage::System(_) | ChatMessage::Context(_) | ChatMessage::Assistant { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent};
    use serde_json::{Value, json};

    use super::super::split;

    fn call(arguments: Value) -> (String, ToolCall) {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.mail_templates"),
            tool: "mail_templates.add".to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        };
        ("m0".to_owned(), call)
    }

    fn user(text: &str) -> ChatMessage {
        ChatMessage::User(vec![ToolContent::Text {
            text: text.to_owned(),
        }])
    }

    fn runs(arguments: Value, messages: &[ChatMessage]) -> bool {
        let (run, refused) = split(vec![call(arguments)], &|_| false, messages, &[], false);
        assert_eq!(run.len() + refused.len(), 1);
        !run.is_empty()
    }

    #[test]
    fn a_call_whose_text_goes_on_with_the_model_s_markup_never_runs() {
        let request = [user("Envoie un mail pour me rappeler d'acheter du pain")];
        for body in [
            "Pense au pain.</think>\n\nC'est fait !\n<tool_call>\n<function=mail_templates.fill>",
            "Pense au pain.\n</tool_call>",
            "Pense au pain.<|im_end|>",
        ] {
            assert!(!runs(json!({ "name": "pain", "body": body }), &request));
            assert!(!runs(json!({ "parts": [{ "text": body }] }), &request));
        }
        assert!(runs(
            json!({ "name": "pain", "body": "Pense au pain." }),
            &request
        ));
        // Ordinary code is no markup of the model.
        assert!(runs(
            json!({ "body": "<p>Pain</p> fn main() {}" }),
            &request
        ));
    }

    #[test]
    fn a_text_about_the_markup_runs_when_the_user_or_a_tool_gave_it() {
        let body = json!({ "body": "La balise </think> ferme la réflexion." });
        assert!(runs(
            body.clone(),
            &[user("Note que </think> ferme la réflexion")]
        ));
        let read = ChatMessage::Tool {
            call_id: "m0".to_owned(),
            text: "let end = \"</think>\";".to_owned(),
        };
        assert!(runs(body.clone(), &[user("Copie ce fichier"), read]));
        // What the model wrote itself gives nothing.
        let answered = ChatMessage::Assistant {
            text: "</think>".to_owned(),
            tool_calls: Vec::new(),
        };
        assert!(!runs(body, &[user("Note ça"), answered]));
    }
}
