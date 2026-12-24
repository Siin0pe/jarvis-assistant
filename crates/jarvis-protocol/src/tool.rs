//! Tools exposed by plugins and calls made by the engine.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::ids::{PluginId, ToolCallId};
use crate::verdict::Decision;
use crate::voice::Lang;

/// A tool as the model sees it (from the plugin's MCP `tools/list`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToolSpec {
    /// Unique name, for example `docx.edit`.
    pub name: String,
    /// What the tool does, for the model.
    pub description: String,
    /// JSON Schema of the arguments.
    pub input_schema: Value,
}

/// A tool's short name for the user, in each of Jarvis's languages
/// ("Search the web", "Chercher sur le web"): what the activity shows.
/// The HUD picks the settings' language, English by default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolLabel {
    /// In English.
    pub en: String,
    /// In French.
    pub fr: String,
}

/// A text the user reads, in each of Jarvis's languages: a tool's summary
/// template, a plugin's notice and its buttons. The core picks the one of
/// the turn or of the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Localized {
    /// In English.
    pub en: String,
    /// In French.
    pub fr: String,
}

impl Localized {
    /// The text in `lang`.
    #[must_use]
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Fr => &self.fr,
        }
    }

    /// Both texts, English first.
    #[must_use]
    pub fn both(&self) -> [&str; 2] {
        [&self.en, &self.fr]
    }
}

/// A tool call requested by the model.
///
/// `arguments` stays untyped here; a tool parses them into its own struct
/// before anything runs (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolCall {
    /// Identifier.
    pub id: ToolCallId,
    /// The plugin that provides the tool.
    pub plugin_id: PluginId,
    /// Name of the tool.
    pub tool: String,
    /// Arguments, as sent by the model.
    pub arguments: Value,
    /// The `PermissionGate` decision, once taken.
    pub decision: Option<Decision>,
    /// The tool's `summary` filled with the arguments, in the turn's
    /// language ("Chercher « météo Lyon »"), so the HUD never shows raw
    /// JSON; `None` without a template.
    pub summary: Option<String>,
    /// The tool's label, set by the gate from the tool's declaration, never
    /// by the model; absent for a tool that declares none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<ToolLabel>,
}

/// The result of a tool call, as sent back to the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolResult {
    /// The call it answers.
    pub call_id: ToolCallId,
    /// Content of the result, or a description of the error (MCP content).
    pub content: Vec<ToolContent>,
    /// How the call ended. The core alone says `refused`: a plugin's
    /// result is `done` or `failed`.
    pub outcome: ToolOutcome,
    /// How to undo what the tool did, when it can be undone (writes backed
    /// up, ADR-0007): the HUD shows an "Annuler" button that sends
    /// `tool.run`, and "annule" said aloud makes the model call it.
    pub undo: Option<Undo>,
    /// What the user is told of a call that changes something, in the turn's
    /// language, whatever the model says of it: what was done when `outcome`
    /// is `done` (« Rappel annulé »), the step that was not when it is
    /// another. The core alone writes it, from the tool's declaration; absent
    /// for a call that changes nothing (ADR-0132).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub receipt: Option<String>,
}

/// How a tool call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolOutcome {
    /// The tool did it.
    Done,
    /// The tool ran and failed, ran over 30 s, or could not be run.
    Failed,
    /// The call never ran: the permission gate refused it, for the user's
    /// answer, a rule, a guarded folder, or a call it could not check.
    Refused,
}

/// A call that undoes another, to a tool of the same plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Undo {
    /// The tool, declared by the same plugin.
    pub tool: String,
    /// Its arguments.
    pub arguments: Value,
    /// Button label, for example "Restaurer le texte d'origine".
    pub label: String,
}

/// One piece of a tool result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ToolContent {
    /// Text.
    Text {
        /// The text.
        text: String,
    },
    /// An image for the model's vision (screen capture, `office.render`, EF-09).
    Image {
        /// MIME type, for example `image/png`.
        mime_type: String,
        /// Base64 data.
        data: String,
    },
    /// A page or a file the tool read, MCP's `resource_link`: the
    /// HUD lists the web pages as the answer's sources, the model reads the
    /// title and the address as one line ([`link_line`]).
    ResourceLink {
        /// Where it is, for example `https://jestjs.io/docs/timeouts`.
        uri: String,
        /// Its name.
        name: String,
        /// Its title for a reader, preferred to `name`.
        title: Option<String>,
        /// What it is.
        description: Option<String>,
        /// MIME type, when known.
        mime_type: Option<String>,
    },
}

/// A [`ToolContent::ResourceLink`] as the model reads it: its title, else
/// its name, and its address, on one line whatever the server wrote.
#[must_use]
pub fn link_line(uri: &str, name: &str, title: Option<&str>) -> String {
    let title = title
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(name);
    let mut line = String::with_capacity(title.len() + uri.len() + 3);
    push_one_line(&mut line, title);
    line.push_str(" <");
    push_one_line(&mut line, uri);
    line.push('>');
    line
}

/// The length in bytes of [`link_line`]'s text, without building it: what
/// counts it (`jarvis-core`'s context budget) gives the same number as the
/// line the model reads.
#[must_use]
pub fn link_line_len(uri: &str, name: &str, title: Option<&str>) -> usize {
    let title = title
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(name);
    one_line_len(title) + 2 + one_line_len(uri) + 1
}

/// Appends `text` with each run of whitespace as one space, and none at the
/// start or the end. The same text as
/// `text.split_whitespace().collect::<Vec<_>>().join(" ")`, without the
/// collection.
fn push_one_line(out: &mut String, text: &str) {
    let mut space = false;
    let mut wrote = false;
    for c in text.chars() {
        if c.is_whitespace() {
            space = wrote;
        } else {
            if space && !out.ends_with(' ') {
                out.push(' ');
            }
            out.push(c);
            space = false;
            wrote = true;
        }
    }
}

/// The bytes [`push_one_line`] would append, without appending them.
fn one_line_len(text: &str) -> usize {
    let (mut bytes, mut words) = (0_usize, 0_usize);
    for word in text.split_whitespace() {
        bytes += word.len();
        words += 1;
    }
    bytes + words.saturating_sub(1)
}

/// Key of the MCP `_meta` field carrying the turn id on every `tools/call`,
/// so a plugin's logs join the core's (ENF-10).
pub const MCP_META_TURN_ID: &str = "jarvis/turnId";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_content_is_tagged_by_its_kind() {
        assert_eq!(
            serde_json::to_value(ToolContent::Text { text: "ok".into() }).unwrap(),
            serde_json::json!({ "type": "text", "text": "ok" })
        );
        assert_eq!(
            serde_json::to_value(ToolContent::Image {
                mime_type: "image/png".into(),
                data: "AAA".into(),
            })
            .unwrap(),
            serde_json::json!({
                "type": "image",
                "mimeType": "image/png",
                "data": "AAA",
            })
        );
    }

    #[test]
    fn a_result_stored_before_the_receipts_still_reads() {
        let stored = serde_json::json!({
            "callId": "c1", "content": [], "outcome": "done", "undo": null,
        });
        let result: ToolResult = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(result.receipt, None);
        assert_eq!(serde_json::to_value(&result).unwrap(), stored);
    }

    #[test]
    fn a_resource_link_is_written_as_mcp_writes_it() {
        let link: ToolContent = serde_json::from_value(serde_json::json!({
            "type": "resource_link",
            "uri": "https://jestjs.io/docs",
            "name": "docs",
            "title": "Délais de connexion dans Jest",
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(&link).unwrap(),
            serde_json::json!({
                "type": "resource_link",
                "uri": "https://jestjs.io/docs",
                "name": "docs",
                "title": "Délais de connexion dans Jest",
                "description": null,
                "mimeType": null,
            })
        );
        let unknown = serde_json::json!({
            "type": "resource_link", "uri": "u", "name": "n", "size": 1,
        });
        assert!(serde_json::from_value::<ToolContent>(unknown).is_err());
    }

    #[test]
    fn a_link_is_one_line_for_the_model() {
        // A blank title is no title.
        assert_eq!(
            link_line("https://a.example/x", "x", Some(" ")),
            "x <https://a.example/x>"
        );
        assert_eq!(
            link_line("https://a.example/x", "x", Some("A\n\nTitle")),
            "A Title <https://a.example/x>"
        );
        assert_eq!(
            link_line("https://a.example/x", "x", None),
            "x <https://a.example/x>"
        );
    }

    #[test]
    fn the_length_counted_is_the_line_built() {
        for (uri, name, title) in [
            ("https://a.example/x", "x", Some(" ")),
            ("https://a.example/x", "x", Some("A\n\nTitle")),
            ("https://a.example/x", "x", None),
            ("  https://a.example/y  ", "y", Some("  Deux   mots  ")),
            ("", "", None),
        ] {
            assert_eq!(
                link_line_len(uri, name, title),
                link_line(uri, name, title).len(),
                "{uri:?} {name:?} {title:?}"
            );
        }
    }

    #[test]
    fn the_mcp_turn_id_meta_is_jarvis_turn_id() {
        assert_eq!(MCP_META_TURN_ID, "jarvis/turnId");
    }
}
