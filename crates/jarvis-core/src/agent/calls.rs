//! Between the model and the protocol: the model's tool calls become checked
//! protocol calls, and tool results become the text the model reads.

use std::collections::HashMap;

use jarvis_protocol::{
    PluginId, RequestedToolCall, ToolCall, ToolCallId, ToolContent, ToolResult, TurnId,
};
use serde_json::Value;

/// Reads the model's tool calls during one turn, giving each a unique id.
#[derive(Debug)]
pub(crate) struct CallReader<'a> {
    owners: &'a HashMap<String, PluginId>,
    turn_id: &'a TurnId,
    made: usize,
}

impl<'a> CallReader<'a> {
    /// A reader for the tools in `owners` (tool name → plugin).
    pub(crate) fn new(owners: &'a HashMap<String, PluginId>, turn_id: &'a TurnId) -> Self {
        Self {
            owners,
            turn_id,
            made: 0,
        }
    }

    /// Turns one of the model's calls into a protocol call, or says what is
    /// wrong with it: an unknown tool, or arguments that are not a JSON
    /// object. The arguments stay a JSON value here: each tool parses them
    /// into its own struct (ADR-0007).
    pub(crate) fn read(&mut self, requested: &RequestedToolCall) -> Result<ToolCall, String> {
        let Some(plugin_id) = self.owners.get(&requested.name) else {
            return Err(format!("unknown tool {:?}", requested.name));
        };
        // Some models send "" for a tool without arguments.
        let raw = if requested.arguments.trim().is_empty() {
            "{}"
        } else {
            &requested.arguments
        };
        match serde_json::from_str::<Value>(raw) {
            Ok(arguments @ Value::Object(_)) => {
                self.made += 1;
                Ok(ToolCall {
                    id: ToolCallId::new(format!("{}.{}", self.turn_id.as_str(), self.made)),
                    plugin_id: plugin_id.clone(),
                    tool: requested.name.clone(),
                    arguments,
                    decision: None,
                    summary: None,
                })
            }
            Ok(_) => Err(format!(
                "arguments of {} are not a JSON object",
                requested.name
            )),
            Err(err) => Err(format!(
                "arguments of {} are not valid JSON: {err}",
                requested.name
            )),
        }
    }
}

/// A successful result made of one text.
pub(crate) fn text_result(call_id: &ToolCallId, text: String) -> ToolResult {
    ToolResult {
        call_id: call_id.clone(),
        content: vec![ToolContent::Text { text }],
        is_error: false,
        undo: None,
    }
}

/// A failed result: refused, timed out, bad arguments.
pub(crate) fn error_result(call_id: &ToolCallId, message: &str) -> ToolResult {
    ToolResult {
        is_error: true,
        ..text_result(call_id, message.to_owned())
    }
}

/// The text the model reads for a result. Images go separately, after the
/// tool messages: chat tool messages carry text only.
pub(crate) fn result_text(result: &ToolResult) -> String {
    let text: Vec<&str> = result
        .content
        .iter()
        .filter_map(|part| match part {
            ToolContent::Text { text } => Some(text.as_str()),
            ToolContent::Image { .. } => None,
        })
        .collect();
    let has_image = result
        .content
        .iter()
        .any(|part| matches!(part, ToolContent::Image { .. }));
    let mut out = text.join("\n");
    if result.is_error {
        out = format!("Error: {out}");
    }
    if has_image {
        out.push_str("\n(image attached below)");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requested(name: &str, arguments: &str) -> RequestedToolCall {
        RequestedToolCall {
            id: "m0".into(),
            name: name.into(),
            arguments: arguments.into(),
        }
    }

    #[test]
    fn reads_known_tools_with_object_arguments_and_numbers_them() {
        let owners = HashMap::from([("files.search".to_owned(), PluginId::new("jarvis.files"))]);
        let turn = TurnId::new("t1");
        let mut reader = CallReader::new(&owners, &turn);

        let first = reader
            .read(&requested("files.search", r#"{"query":"x"}"#))
            .unwrap();
        assert_eq!(first.id.as_str(), "t1.1");
        assert_eq!(first.plugin_id.as_str(), "jarvis.files");
        // No arguments at all is an empty object.
        assert_eq!(
            reader
                .read(&requested("files.search", ""))
                .unwrap()
                .id
                .as_str(),
            "t1.2"
        );
    }

    #[test]
    fn says_what_is_wrong() {
        let owners = HashMap::from([("files.search".to_owned(), PluginId::new("jarvis.files"))]);
        let turn = TurnId::new("t1");
        let mut reader = CallReader::new(&owners, &turn);
        for (name, arguments, problem) in [
            ("files.nope", "{}", "unknown tool"),
            ("files.search", "[1]", "not a JSON object"),
            ("files.search", "{oops", "not valid JSON"),
        ] {
            let error = reader.read(&requested(name, arguments)).unwrap_err();
            assert!(error.contains(problem), "{error}");
        }
    }

    #[test]
    fn writes_results_for_the_model() {
        let id = ToolCallId::new("t1.1");
        assert_eq!(result_text(&error_result(&id, "refused")), "Error: refused");
        let with_image = ToolResult {
            call_id: id,
            content: vec![
                ToolContent::Text {
                    text: "capture".into(),
                },
                ToolContent::Image {
                    mime_type: "image/png".into(),
                    data: "x".into(),
                },
            ],
            is_error: false,
            undo: None,
        };
        assert_eq!(result_text(&with_image), "capture\n(image attached below)");
    }
}
