//! Reads the human-readable name of the object a registered server's tool call
//! acts on, before the permission gate shows its card (for example a Google
//! Drive file's title from `get_file_metadata`, ADR-0238).

use jarvis_protocol::{
    CallCard, CallRefusal, Lang, MCP_META_TURN_ID, ObjectKind, ToolCall, TurnId,
};
use rmcp::model::{CallToolRequestParams, CallToolResult, MetaObject, RequestMetaObject};
use serde_json::{Map, Value};

/// How a server looks up the name of the object a tool call acts on, when the
/// call names it only by an identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ObjectLookup {
    /// Tools whose card must name the object before running.
    pub(crate) tools: &'static [&'static str],
    /// The read-only tool called on the same server to read its name.
    pub(crate) lookup_tool: &'static str,
    /// What that tool names.
    pub(crate) kind: ObjectKind,
    /// The identifier argument on both the call and the lookup tool.
    pub(crate) id_arg: &'static str,
    /// The field mask sent as `fields`, so the server returns the name and
    /// nothing else; empty when the lookup tool takes none.
    pub(crate) fields: &'static [&'static str],
    /// Where the lookup's structured JSON holds the name, as a JSON pointer.
    pub(crate) name_pointer: &'static str,
}

/// How a registered server words the cards of its changes, and what it
/// refuses because a card could not show it.
#[derive(Clone, Copy)]
pub(crate) struct ObjectCards {
    pub(crate) refusal: fn(&ToolCall) -> Option<CallRefusal>,
    /// The second argument is the object's name, when the server read it.
    pub(crate) card: fn(&ToolCall, Option<&str>, Lang) -> Option<CallCard>,
}

impl std::fmt::Debug for ObjectCards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ObjectCards").finish_non_exhaustive()
    }
}

impl ObjectLookup {
    /// The lookup tool called for `tool`, when this lookup applies to it.
    #[must_use]
    pub(crate) fn lookup_tool_for(&self, tool: &str) -> Option<&'static str> {
        self.tools.contains(&tool).then_some(self.lookup_tool)
    }

    /// The `tools/call` parameters to read the name of `call`'s object, with
    /// `turn_id` in `_meta` (ENF-10); `None` when `call` has no non-empty
    /// string value for [`id_arg`](Self::id_arg).
    #[must_use]
    pub(crate) fn request(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
    ) -> Option<CallToolRequestParams> {
        let id = call
            .arguments
            .get(self.id_arg)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())?;
        // Copies: the call and the turn's id are lent, the request owns its own.
        let mut arguments = Map::with_capacity(2);
        arguments.insert(self.id_arg.to_owned(), Value::String(id.to_owned()));
        if !self.fields.is_empty() {
            let fields = self.fields.iter().map(|&field| field.into()).collect();
            arguments.insert("fields".to_owned(), Value::Array(fields));
        }
        let mut meta = Map::with_capacity(1);
        meta.insert(
            MCP_META_TURN_ID.to_owned(),
            Value::String(turn_id.as_str().to_owned()),
        );
        let mut params = CallToolRequestParams::new(self.lookup_tool);
        params.arguments = Some(arguments);
        params.meta = Some(RequestMetaObject(MetaObject(meta)));
        Some(params)
    }

    /// The object's name from the lookup's structured JSON, never from free
    /// text; `None` on an error result, a missing field or a value with no
    /// visible character.
    #[must_use]
    pub(crate) fn extract_name(&self, result: &CallToolResult) -> Option<String> {
        if result.is_error.unwrap_or(false) {
            return None;
        }
        let raw = result
            .structured_content
            .as_ref()?
            .pointer(self.name_pointer)
            .and_then(Value::as_str)?;
        jarvis_protocol::connection::cleaned(raw)
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use serde_json::json;

    use super::{
        CallToolResult, MCP_META_TURN_ID, ObjectKind, ObjectLookup, ToolCall, TurnId, Value,
    };

    const DRIVE: ObjectLookup = ObjectLookup {
        tools: &["copy_file", "update_file", "share_file", "trash_file"],
        lookup_tool: "get_file_metadata",
        kind: ObjectKind::File,
        id_arg: "fileId",
        fields: &[],
        name_pointer: "/title",
    };

    const SHEETS: ObjectLookup = ObjectLookup {
        tools: &["update_values"],
        lookup_tool: "get_spreadsheet",
        kind: ObjectKind::Spreadsheet,
        id_arg: "spreadsheetId",
        fields: &["properties.title"],
        name_pointer: "/content/properties/title",
    };

    fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("mcp:drive"),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    #[test]
    fn builds_the_metadata_request_with_the_turn_id() {
        let params = DRIVE
            .request(
                &TurnId::new("t-9"),
                &call("trash_file", json!({ "fileId": "f1" })),
            )
            .expect("a lookup request");
        let wire = serde_json::to_value(&params).unwrap();
        assert_eq!(wire["name"], "get_file_metadata");
        assert_eq!(wire["arguments"], json!({ "fileId": "f1" }));
        assert_eq!(wire["_meta"][MCP_META_TURN_ID], "t-9");
    }

    #[test]
    fn a_spreadsheet_is_asked_for_its_title_alone_and_read_where_it_is_nested() {
        let params = SHEETS
            .request(
                &TurnId::new("t-9"),
                &call("update_values", json!({ "spreadsheetId": "s1" })),
            )
            .expect("a lookup request");
        let wire = serde_json::to_value(&params).unwrap();
        assert_eq!(wire["name"], "get_spreadsheet");
        assert_eq!(
            wire["arguments"],
            json!({ "spreadsheetId": "s1", "fields": ["properties.title"] })
        );
        let answer = |content: Value| -> CallToolResult {
            serde_json::from_value(json!({ "content": [], "structuredContent": content })).unwrap()
        };
        let named = answer(json!({ "content": { "properties": { "title": "Dépenses" } } }));
        assert_eq!(SHEETS.extract_name(&named).as_deref(), Some("Dépenses"));
        assert_eq!(
            SHEETS.extract_name(&answer(json!({ "title": "Dépenses" }))),
            None
        );
    }

    #[test]
    fn keeps_the_id_verbatim_for_the_lookup_request() {
        let params = DRIVE
            .request(
                &TurnId::new("t-9"),
                &call("trash_file", json!({ "fileId": " f1 " })),
            )
            .expect("a lookup request");
        let wire = serde_json::to_value(&params).unwrap();
        assert_eq!(wire["arguments"], json!({ "fileId": " f1 " }));
    }

    #[test]
    fn refuses_a_missing_or_blank_id() {
        for arguments in [
            json!({}),
            json!({ "fileId": "" }),
            json!({ "fileId": "   " }),
            json!({ "fileId": 42 }),
        ] {
            assert!(
                DRIVE
                    .request(&TurnId::new("t-1"), &call("trash_file", arguments))
                    .is_none()
            );
        }
    }

    #[test]
    fn reads_only_the_structured_title_and_ignores_errors_or_plain_text() {
        let ok: CallToolResult = serde_json::from_value(json!({
            "content": [{ "type": "text", "text": "Faux nom" }],
            "structuredContent": { "title": "Contrat.pdf" },
        }))
        .unwrap();
        assert_eq!(DRIVE.extract_name(&ok).as_deref(), Some("Contrat.pdf"));

        let text_only: CallToolResult = serde_json::from_value(json!({
            "content": [{ "type": "text", "text": r#"{"title":"Faux.pdf"}"# }],
        }))
        .unwrap();
        assert_eq!(DRIVE.extract_name(&text_only), None);

        let errored: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": { "title": "Contrat.pdf" },
            "isError": true,
        }))
        .unwrap();
        assert_eq!(DRIVE.extract_name(&errored), None);

        let reordering: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": { "title": "Frais\u{202e}2026\u{2028}bis" },
        }))
        .unwrap();
        assert_eq!(
            DRIVE.extract_name(&reordering).as_deref(),
            Some("Frais 2026 bis")
        );

        let blank: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": { "title": " \n " },
        }))
        .unwrap();
        assert_eq!(DRIVE.extract_name(&blank), None);
    }

    #[test]
    fn refuses_a_title_with_no_visible_character_and_keeps_visible_names_unchanged() {
        let answer = |title: &str| -> CallToolResult {
            serde_json::from_value(json!({
                "content": [],
                "structuredContent": { "title": title },
            }))
            .unwrap()
        };
        for invisible in [
            "\u{200b}",
            "\u{200d}\u{fe0f}",
            "\u{3164}",
            "\u{2800}",
            " \u{200b} \u{2800}\u{00a0}\u{3164} \u{200d}\u{fe0f} ",
        ] {
            assert_eq!(
                DRIVE.extract_name(&answer(invisible)),
                None,
                "{invisible:?}"
            );
        }
        for visible in ["Été 👨‍👩‍👧.pdf", "Budget\u{200b}2026.pdf"] {
            assert_eq!(
                DRIVE.extract_name(&answer(visible)).as_deref(),
                Some(visible)
            );
        }
    }
}
