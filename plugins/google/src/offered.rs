//! Which tools of a registered server the model gets, and how they are
//! described (ADR-0239, ADR-0238): a tool that sends says everything it sends
//! in its arguments, so the card shows the user all of it. A compound write
//! tool whose requests no card could show is replaced by narrow translated
//! actions that the session turns into the server's call right before sending.

use std::fmt;
use std::sync::Arc;

use rmcp::model::Tool;
use serde_json::{Map, Value};

/// What Jarvis changes in a server's list of tools.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Offered {
    /// Which of the server's tools the model gets.
    pub(crate) kept: Kept,
    /// Tools given in other words, without some of their arguments.
    pub(crate) reworded: &'static [Reworded],
    /// Narrow actions shown to the model and the card in place of a compound
    /// server tool (ADR-0238).
    pub(crate) translated: &'static [Translated],
}

/// Which of a server's tools the model gets.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kept {
    /// All of them but these: their arguments alone do not say what they do.
    AllBut(&'static [&'static str]),
    /// These only, in the server's words: a tool the server adds later is
    /// not offered.
    Only(&'static [&'static str]),
    /// Those described in `reworded` only: a tool the server adds later
    /// would have a card that shows nothing of what it writes.
    Reworded,
}

impl Default for Kept {
    /// A server Jarvis knows nothing of keeps all its tools.
    fn default() -> Self {
        Self::AllBut(&[])
    }
}

/// A tool described by Jarvis rather than by its server.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reworded {
    /// Its name.
    pub(crate) tool: &'static str,
    /// What the model reads of it.
    pub(crate) description: &'static str,
    /// The arguments the model does not get: the card could not show them,
    /// or their default is what Jarvis needs.
    pub(crate) without: &'static [&'static str],
    /// The arguments described by Jarvis, each with its text: a server's
    /// long one takes the room of several tools in the context.
    pub(crate) described: &'static [(&'static str, &'static str)],
}

/// A simple action offered to the model and confirmed on a card, translated
/// into one call to a compound server tool right before sending (ADR-0238).
#[derive(Clone, Copy)]
pub(crate) struct Translated {
    /// Its name, unique across every service.
    pub(crate) name: &'static str,
    /// What the model reads of it.
    pub(crate) description: &'static str,
    /// The server tool called in its place, never offered to the model.
    pub(crate) target: &'static str,
    /// Its required string arguments, each with its description.
    pub(crate) parameters: &'static [(&'static str, &'static str)],
    /// Turns the action's arguments into `target`'s arguments.
    pub(crate) translate: fn(&Value) -> Result<Map<String, Value>, String>,
}

impl fmt::Debug for Translated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Translated")
            .field("name", &self.name)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

/// The target server call produced by translating an action (ADR-0238).
pub(crate) struct TranslatedCall {
    pub(crate) tool: &'static str,
    pub(crate) arguments: Map<String, Value>,
}

impl Offered {
    /// `tools` as the model gets them.
    pub(crate) fn apply(self, tools: Vec<Tool>) -> Vec<Tool> {
        let available: Vec<bool> = self
            .translated
            .iter()
            .map(|action| tools.iter().any(|tool| tool.name.as_ref() == action.target))
            .collect();
        let mut offered: Vec<Tool> = tools
            .into_iter()
            .filter(|tool| {
                !self.is_target(&tool.name)
                    && match self.kept {
                        Kept::AllBut(left_out) => !left_out.contains(&tool.name.as_ref()),
                        Kept::Only(named) => named.contains(&tool.name.as_ref()),
                        Kept::Reworded => self.reworded(&tool.name).is_some(),
                    }
            })
            .map(|mut tool| {
                if let Some(reworded) = self.reworded(&tool.name) {
                    tool.description = Some(reworded.description.into());
                    let schema = Arc::make_mut(&mut tool.input_schema);
                    if let Some(arguments) =
                        schema.get_mut("properties").and_then(Value::as_object_mut)
                    {
                        arguments.retain(|name, _| !reworded.without.contains(&name.as_str()));
                        for &(name, text) in reworded.described {
                            if let Some(argument) =
                                arguments.get_mut(name).and_then(Value::as_object_mut)
                            {
                                argument.insert("description".to_owned(), text.into());
                            }
                        }
                        // Definitions no argument left refers to.
                        let refers = serde_json::to_string(arguments)
                            .map_or(true, |text| text.contains("\"$ref\""));
                        if !refers {
                            schema.remove("$defs");
                        }
                    }
                }
                tool
            })
            .collect();
        for (action, present) in self.translated.iter().zip(available) {
            if present {
                offered.push(Tool::new(
                    action.name,
                    action.description,
                    Arc::new(schema(action.parameters)),
                ));
            }
        }
        offered
    }

    /// Whether `tool` is the hidden target of a translated action.
    pub(crate) fn is_target(self, tool: &str) -> bool {
        self.translated.iter().any(|action| action.target == tool)
    }

    /// Translates `tool` and `arguments` into its target server tool and
    /// arguments, when `tool` is a translated action; `None` for any other.
    pub(crate) fn translate(
        self,
        tool: &str,
        arguments: &Value,
    ) -> Option<Result<TranslatedCall, String>> {
        let action = self.translated.iter().find(|action| action.name == tool)?;
        Some(
            (action.translate)(arguments).map(|arguments| TranslatedCall {
                tool: action.target,
                arguments,
            }),
        )
    }

    /// The argument of a call to `tool` that the model was not given, and
    /// used all the same.
    pub(crate) fn unshown(self, tool: &str, arguments: &Value) -> Option<&'static str> {
        self.reworded(tool)?
            .without
            .iter()
            .copied()
            .find(|&name| arguments.get(name).is_some())
    }

    fn reworded(self, tool: &str) -> Option<&'static Reworded> {
        self.reworded.iter().find(|reworded| reworded.tool == tool)
    }
}

/// JSON Schema of a translated action: a closed object of required strings.
fn schema(parameters: &[(&str, &str)]) -> Map<String, Value> {
    let mut properties = Map::with_capacity(parameters.len());
    let mut required = Vec::with_capacity(parameters.len());
    for &(name, description) in parameters {
        let mut field = Map::with_capacity(2);
        field.insert("type".to_owned(), Value::String("string".to_owned()));
        field.insert(
            "description".to_owned(),
            Value::String(description.to_owned()),
        );
        properties.insert(name.to_owned(), Value::Object(field));
        required.push(Value::String(name.to_owned()));
    }
    let mut root = Map::with_capacity(4);
    root.insert("type".to_owned(), Value::String("object".to_owned()));
    root.insert("properties".to_owned(), Value::Object(properties));
    root.insert("required".to_owned(), Value::Array(required));
    root.insert("additionalProperties".to_owned(), Value::Bool(false));
    root
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Kept, Map, Offered, Reworded, Tool, Translated, Value};

    fn translate_stub(arguments: &Value) -> Result<Map<String, Value>, String> {
        let text = arguments
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing `text`".to_owned())?;
        let mut out = Map::with_capacity(1);
        out.insert("requests".to_owned(), json!([{ "insert": text }]));
        Ok(out)
    }

    const OFFERED: Offered = Offered {
        kept: Kept::AllBut(&["reply"]),
        reworded: &[Reworded {
            tool: "send",
            description: "Ours.",
            without: &["draftId"],
            described: &[("to", "Our words.")],
        }],
        translated: &[Translated {
            name: "append_note",
            description: "Adds text.",
            target: "batch_note",
            parameters: &[("text", "Text to add.")],
            translate: translate_stub,
        }],
    };

    fn tool(name: &str) -> Tool {
        serde_json::from_value(json!({
            "name": name,
            "description": "Theirs.",
            "inputSchema": {
                "type": "object",
                "properties": { "to": {}, "draftId": { "$ref": "#/$defs/Id" } },
                "$defs": { "Id": { "type": "string" } },
            },
        }))
        .expect("a tool")
    }

    #[test]
    fn a_tool_is_left_out_or_given_without_what_the_card_cannot_show() {
        let tools = OFFERED.apply(vec![tool("reply"), tool("send"), tool("read")]);
        let [send, read] = tools.as_slice() else {
            panic!("two tools stay: {tools:?}");
        };
        assert_eq!(send.description.as_deref(), Some("Ours."));
        assert_eq!(
            send.input_schema.get("properties"),
            Some(&json!({ "to": { "description": "Our words." } }))
        );
        assert_eq!(send.input_schema.get("$defs"), None);
        assert_eq!(read.description.as_deref(), Some("Theirs."));
        assert_eq!(
            read.input_schema.get("properties"),
            Some(&json!({ "to": {}, "draftId": { "$ref": "#/$defs/Id" } }))
        );
        assert!(read.input_schema.contains_key("$defs"));
    }

    #[test]
    fn a_closed_list_offers_no_tool_it_does_not_name() {
        let offered = Offered {
            kept: Kept::Only(&["read"]),
            ..Offered::default()
        };
        let tools = offered.apply(vec![tool("read"), tool("a_tool_added_later")]);
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        assert_eq!(names, ["read"]);
        assert_eq!(tools[0].description.as_deref(), Some("Theirs."));
    }

    #[test]
    fn a_translated_action_replaces_its_target_and_only_when_present() {
        let tools = OFFERED.apply(vec![tool("read"), tool("batch_note")]);
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        assert_eq!(names, ["read", "append_note"]);
        assert_eq!(
            Value::Object(tools[1].input_schema.as_ref().clone()),
            json!({
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "Text to add." },
                },
                "required": ["text"],
                "additionalProperties": false,
            })
        );
        assert!(OFFERED.is_target("batch_note"));
        assert!(!OFFERED.is_target("read"));
        let translated = OFFERED
            .translate("append_note", &json!({ "text": "salut" }))
            .expect("a translated action")
            .expect("valid arguments");
        assert_eq!(translated.tool, "batch_note");
        assert_eq!(
            Value::Object(translated.arguments),
            json!({ "requests": [{ "insert": "salut" }] })
        );
        assert!(OFFERED.translate("read", &json!({})).is_none());
    }

    #[test]
    fn an_argument_the_model_was_not_given_is_found() {
        assert_eq!(
            OFFERED.unshown("send", &json!({ "draftId": "r1" })),
            Some("draftId")
        );
        assert_eq!(OFFERED.unshown("send", &json!({ "to": ["a"] })), None);
        assert_eq!(OFFERED.unshown("read", &json!({ "draftId": "r1" })), None);
    }
}
