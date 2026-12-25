//! Which tools of a registered server the model gets, and how they are
//! described (ADR-0122): a tool that sends says everything it sends in its
//! arguments, so the card shows the user all of it.

use rmcp::model::Tool;
use serde_json::Value;

/// What Jarvis changes in a server's list of tools.
#[derive(Debug, Clone, Copy, Default)]
pub struct Offered {
    /// Which of the server's tools the model gets.
    pub kept: Kept,
    /// Tools given in other words, without some of their arguments.
    pub reworded: &'static [Reworded],
}

/// Which of a server's tools the model gets.
#[derive(Debug, Clone, Copy)]
pub enum Kept {
    /// All of them but these: their arguments alone do not say what they do.
    AllBut(&'static [&'static str]),
    /// Those of [`Offered::reworded`] only: a tool the server adds later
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
pub struct Reworded {
    /// Its name.
    pub tool: &'static str,
    /// What the model reads of it.
    pub description: &'static str,
    /// The arguments the model does not get: the card could not show them,
    /// or their default is what Jarvis needs.
    pub without: &'static [&'static str],
    /// The arguments described by Jarvis, each with its text: a server's
    /// long one takes the room of several tools in the context.
    pub described: &'static [(&'static str, &'static str)],
}

impl Offered {
    /// `tools` as the model gets them.
    pub(crate) fn apply(self, tools: Vec<Tool>) -> Vec<Tool> {
        tools
            .into_iter()
            .filter(|tool| match self.kept {
                Kept::AllBut(left_out) => !left_out.contains(&tool.name.as_ref()),
                Kept::Reworded => self.reworded(&tool.name).is_some(),
            })
            .map(|mut tool| {
                if let Some(reworded) = self.reworded(&tool.name) {
                    tool.description = Some(reworded.description.into());
                    let schema = std::sync::Arc::make_mut(&mut tool.input_schema);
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
            .collect()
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const OFFERED: Offered = Offered {
        kept: Kept::AllBut(&["reply"]),
        reworded: &[Reworded {
            tool: "send",
            description: "Ours.",
            without: &["draftId"],
            described: &[("to", "Our words.")],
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
    fn an_argument_the_model_was_not_given_is_found() {
        assert_eq!(
            OFFERED.unshown("send", &json!({ "draftId": "r1" })),
            Some("draftId")
        );
        assert_eq!(OFFERED.unshown("send", &json!({ "to": ["a"] })), None);
        assert_eq!(OFFERED.unshown("read", &json!({ "draftId": "r1" })), None);
    }
}
