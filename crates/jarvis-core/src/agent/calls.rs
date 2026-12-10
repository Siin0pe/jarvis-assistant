//! Between the model and the protocol: the model's tool calls become checked
//! protocol calls, and tool results become the text the model reads.

use std::borrow::Cow;
use std::collections::HashMap;

use jarvis_protocol::{
    PluginId, RequestedToolCall, ToolCall, ToolCallId, ToolContent, ToolResult, TurnId,
};
use jarvis_protocol::{ToolOutcome, link_line};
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
                    label: None,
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
        outcome: ToolOutcome::Done,
        undo: None,
    }
}

/// A failed result: timed out, bad arguments, no such tool.
pub(crate) fn error_result(call_id: &ToolCallId, message: &str) -> ToolResult {
    ToolResult {
        outcome: ToolOutcome::Failed,
        ..text_result(call_id, message.to_owned())
    }
}

/// The result of a call that never ran, refused for `reason` (JAR-172).
pub(crate) fn refused_result(call_id: &ToolCallId, reason: &str) -> ToolResult {
    ToolResult {
        outcome: ToolOutcome::Refused,
        ..text_result(call_id, format!("refused: {reason}"))
    }
}

/// The text the model reads for a result. Images go separately, after the
/// tool messages: chat tool messages carry text only.
pub(crate) fn result_text(result: &ToolResult) -> String {
    let mut out = String::new();
    let mut first = true;
    let mut has_image = false;
    for part in &result.content {
        let line = match part {
            ToolContent::Text { text } => Some(Cow::Borrowed(text.as_str())),
            ToolContent::Image { .. } => {
                has_image = true;
                None
            }
            ToolContent::ResourceLink {
                uri, name, title, ..
            } => Some(Cow::Owned(link_line(uri, name, title.as_deref()))),
        };
        let Some(line) = line else {
            continue;
        };
        if !first {
            out.push('\n');
        }
        out.push_str(&line);
        first = false;
    }
    // A refusal is an error to the model too: it did not happen.
    if result.outcome != ToolOutcome::Done {
        out.insert_str(0, "Error: ");
    }
    if has_image {
        out.push_str("\n(image attached below)");
    }
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn the_model_reads_a_link_as_its_title_and_address() {
        let mut result = text_result(&ToolCallId::new("c1"), "lu".to_owned());
        result.content.push(ToolContent::ResourceLink {
            uri: "https://jestjs.io/docs".to_owned(),
            name: "docs".to_owned(),
            title: Some("Délais".to_owned()),
            description: Some("not sent".to_owned()),
            mime_type: None,
        });
        assert_eq!(result_text(&result), "lu\nDélais <https://jestjs.io/docs>");
    }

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
            outcome: ToolOutcome::Done,
            undo: None,
        };
        assert_eq!(result_text(&with_image), "capture\n(image attached below)");
    }

    /// Any JSON value without floats: a float may not survive a round trip
    /// through text, and the property compares values.
    fn json_value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::Bool),
            any::<i64>().prop_map(Value::from),
            any::<String>().prop_map(Value::String),
        ];
        leaf.prop_recursive(4, 32, 6, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
                prop::collection::btree_map(any::<String>(), inner, 0..6)
                    .prop_map(|map| Value::Object(map.into_iter().collect())),
            ]
        })
    }

    fn owners() -> HashMap<String, PluginId> {
        HashMap::from([("files.search".to_owned(), PluginId::new("jarvis.files"))])
    }

    proptest! {
        #[test]
        fn reads_exactly_the_objects_and_numbers_them(
            values in prop::collection::vec(json_value(), 1..6),
            padding in "[ \t\r\n]{0,3}",
        ) {
            let owners = owners();
            let turn = TurnId::new("t1");
            let mut reader = CallReader::new(&owners, &turn);
            let mut made = 0;
            for value in values {
                let text = format!("{padding}{value}{padding}");
                let read = reader.read(&requested("files.search", &text));
                if value.is_object() {
                    made += 1;
                    let call = read.map_err(TestCaseError::fail)?;
                    prop_assert_eq!(call.id.as_str(), format!("t1.{made}"));
                    prop_assert_eq!(call.arguments, value);
                } else {
                    prop_assert!(read.is_err(), "{}", text);
                }
            }
        }

        #[test]
        fn cut_arguments_are_refused(
            value in prop::collection::btree_map(any::<String>(), json_value(), 1..4),
            cut in any::<usize>(),
        ) {
            let text = Value::Object(value.into_iter().collect()).to_string();
            let cut = text.char_indices().map(|(at, _)| at).nth(cut % text.chars().count());
            let prefix = &text[..cut.unwrap_or_default()];
            prop_assume!(!prefix.trim().is_empty());
            let owners = owners();
            let turn = TurnId::new("t1");
            let error = CallReader::new(&owners, &turn)
                .read(&requested("files.search", prefix))
                .unwrap_err();
            prop_assert!(error.contains("not valid JSON"), "{}", error);
        }

        #[test]
        fn any_text_is_a_call_with_object_arguments_or_an_error(
            name in prop_oneof![Just("files.search".to_owned()), any::<String>()],
            arguments in any::<String>(),
        ) {
            let owners = owners();
            let turn = TurnId::new("t1");
            match CallReader::new(&owners, &turn).read(&requested(&name, &arguments)) {
                Ok(call) => {
                    prop_assert_eq!(call.tool.as_str(), "files.search");
                    prop_assert!(call.arguments.is_object());
                }
                Err(error) => prop_assert!(!error.is_empty()),
            }
        }
    }
}
