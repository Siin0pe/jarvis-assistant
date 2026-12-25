//! Google Docs' tools and translated actions (ADR-0148): `read_doc` is
//! offered directly, and `update_doc` is hidden behind `append_to_doc` and
//! `replace_in_doc`, translated right before sending.

use jarvis_protocol::connection::docs;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::object_lookup::ObjectLookup;
use crate::offered::{Kept, Offered, Reworded, Translated};

const DOCUMENT_ID: (&str, &str) = (
    "documentId",
    "The Google Docs document id, from the link the user pasted \
     (docs.google.com/document/d/ID/edit) or from search_files when Google Drive is linked.",
);

/// Google Docs' tools as the model gets them (ADR-0148): `read_doc` alone from
/// Google's list, and two narrow translated actions backed by `update_doc`.
pub(super) const OFFERED: Offered = Offered {
    kept: Kept::Reworded,
    reworded: &[Reworded {
        tool: docs::READ_DOC,
        description: "Reads the text and title of a Google Docs document by its `documentId`. \
            `documentId` is in the link the user pasted (docs.google.com/document/d/ID/edit) or \
            comes from search_files when Google Drive is linked; otherwise ask the user for the \
            link, or to link Google Drive to find the document by name. A very long document is \
            read in part: tell the user when it is cut.",
        without: &["commentsIncluded"],
        described: &[],
    }],
    translated: &[
        Translated {
            name: docs::APPEND_TO_DOC,
            description: "Adds plain `text` to the end of a Google Docs document. The user reads \
                the document's name and the whole text on a card before anything is written. \
                `documentId` is in the link the user pasted (docs.google.com/document/d/ID/edit) \
                or comes from search_files when Google Drive is linked; otherwise ask the user \
                for the link, or to link Google Drive to find the document by name.",
            target: docs::UPDATE_DOC,
            parameters: &[
                DOCUMENT_ID,
                ("text", "Plain text to add at the end of the document."),
            ],
            translate: translate_append,
        },
        Translated {
            name: docs::REPLACE_IN_DOC,
            description: "Replaces every occurrence of `find` (exact text, case-sensitive, no \
                regular expression) with `replace` throughout a Google Docs document. The user \
                reads the document's name and both texts on a card before anything changes. \
                `documentId` is in the link the user pasted (docs.google.com/document/d/ID/edit) \
                or comes from search_files when Google Drive is linked; otherwise ask the user \
                for the link, or to link Google Drive to find the document by name.",
            target: docs::UPDATE_DOC,
            parameters: &[
                DOCUMENT_ID,
                (
                    "find",
                    "Exact text to replace, case-sensitive. Every occurrence in the document \
                     changes.",
                ),
                ("replace", "Text that replaces every occurrence of `find`."),
            ],
            translate: translate_replace,
        },
    ],
};

/// Reads a document's title from Google before showing the card for a Docs
/// change (ADR-0148). Only `title` is kept from `read_doc`'s structured
/// answer; deduced from the REST API and `ReadDocResponse`, never tried with
/// a real account.
pub(super) const OBJECT: ObjectLookup = ObjectLookup {
    tools: docs::CHANGES,
    lookup_tool: docs::READ_DOC,
    id_arg: "documentId",
    fields: &[],
    name_pointer: "/content/title",
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendArguments {
    #[serde(rename = "documentId")]
    document_id: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceArguments {
    #[serde(rename = "documentId")]
    document_id: String,
    find: String,
    replace: String,
}

/// Translates `append_to_doc` into one `update_doc` `insertText` request at
/// the end of the main document body (`endOfSegmentLocation` with empty
/// `segmentId`, Google Docs API v1).
fn translate_append(arguments: &Value) -> Result<Map<String, Value>, String> {
    let read = AppendArguments::deserialize(arguments).map_err(|err| err.to_string())?;
    if read.document_id.trim().is_empty() {
        return Err("Nothing was done: `documentId` is empty.".to_owned());
    }
    if read.text.is_empty() {
        return Err("Nothing was done: `text` is empty.".to_owned());
    }
    Ok(update_request(
        read.document_id,
        json!({
            "insertText": {
                "text": read.text,
                "endOfSegmentLocation": { "segmentId": "" },
            },
        }),
    ))
}

/// Translates `replace_in_doc` into one `update_doc` `replaceAllText` request
/// with `matchCase: true` and literal matching (no regular expression).
fn translate_replace(arguments: &Value) -> Result<Map<String, Value>, String> {
    let read = ReplaceArguments::deserialize(arguments).map_err(|err| err.to_string())?;
    if read.document_id.trim().is_empty() {
        return Err("Nothing was done: `documentId` is empty.".to_owned());
    }
    if read.find.is_empty() {
        return Err("Nothing was done: `find` is empty.".to_owned());
    }
    Ok(update_request(
        read.document_id,
        json!({
            "replaceAllText": {
                "containsText": {
                    "text": read.find,
                    "matchCase": true,
                },
                "replaceText": read.replace,
            },
        }),
    ))
}

fn update_request(document_id: String, request: Value) -> Map<String, Value> {
    let mut out = Map::with_capacity(2);
    out.insert("documentId".to_owned(), Value::String(document_id));
    out.insert("requests".to_owned(), Value::Array(vec![request]));
    out
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCall, ToolCallId, TurnId};
    use rmcp::model::{CallToolResult, Tool};

    use super::*;

    fn raw_tool(name: &str, properties: &Value) -> Tool {
        serde_json::from_value(json!({
            "name": name,
            "description": "Google's.",
            "inputSchema": { "type": "object", "properties": properties },
        }))
        .expect("valid tool")
    }

    #[test]
    fn offers_read_doc_and_the_two_translated_actions_never_update_doc() {
        let all = vec![
            raw_tool(
                "read_doc",
                &json!({ "documentId": {}, "commentsIncluded": {} }),
            ),
            raw_tool("update_doc", &json!({ "documentId": {}, "requests": {} })),
            raw_tool("a_tool_google_adds_later", &json!({})),
        ];
        let offered = OFFERED.apply(all);
        let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_ref()).collect();
        assert_eq!(names, ["read_doc", "append_to_doc", "replace_in_doc"]);
        assert!(!names.contains(&"update_doc"));
        assert_eq!(
            offered[0].input_schema["properties"],
            json!({ "documentId": {} })
        );
        assert_eq!(
            OFFERED.unshown(
                "read_doc",
                &json!({ "documentId": "d1", "commentsIncluded": true })
            ),
            Some("commentsIncluded")
        );
        assert!(OFFERED.is_target("update_doc"));
    }

    #[test]
    fn translates_append_and_replace_into_exact_update_doc_requests() {
        let append = OFFERED
            .translate(
                "append_to_doc",
                &json!({ "documentId": "doc-42", "text": "Fin du compte rendu." }),
            )
            .expect("append_to_doc is translated")
            .expect("valid append");
        assert_eq!(append.tool, "update_doc");
        assert_eq!(
            Value::Object(append.arguments),
            json!({
                "documentId": "doc-42",
                "requests": [{
                    "insertText": {
                        "text": "Fin du compte rendu.",
                        "endOfSegmentLocation": { "segmentId": "" },
                    },
                }],
            })
        );

        let replace = OFFERED
            .translate(
                "replace_in_doc",
                &json!({ "documentId": "doc-42", "find": "Brouillon", "replace": "Final" }),
            )
            .expect("replace_in_doc is translated")
            .expect("valid replace");
        assert_eq!(replace.tool, "update_doc");
        assert_eq!(
            Value::Object(replace.arguments),
            json!({
                "documentId": "doc-42",
                "requests": [{
                    "replaceAllText": {
                        "containsText": { "text": "Brouillon", "matchCase": true },
                        "replaceText": "Final",
                    },
                }],
            })
        );

        for (tool, bad) in [
            ("append_to_doc", json!({ "documentId": " ", "text": "a" })),
            ("append_to_doc", json!({ "documentId": "d1", "text": "" })),
            (
                "append_to_doc",
                json!({ "documentId": "d1", "text": "a", "extra": 1 }),
            ),
            (
                "replace_in_doc",
                json!({ "documentId": "d1", "find": "", "replace": "b" }),
            ),
            (
                "replace_in_doc",
                json!({ "documentId": "d1", "find": "a", "replace": "b", "matchCase": false }),
            ),
        ] {
            assert!(
                OFFERED.translate(tool, &bad).unwrap().is_err(),
                "{tool}: {bad}"
            );
        }
    }

    #[test]
    fn reads_the_title_from_read_doc_for_both_change_actions() {
        for tool in ["append_to_doc", "replace_in_doc"] {
            assert_eq!(OBJECT.lookup_tool_for(tool), Some("read_doc"));
        }
        assert_eq!(OBJECT.lookup_tool_for("read_doc"), None);

        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("mcp:docs"),
            tool: "append_to_doc".to_owned(),
            arguments: json!({ "documentId": "d1", "text": "Suite" }),
            decision: None,
            summary: None,
            label: None,
        };
        let request = OBJECT.request(&TurnId::new("t1"), &call).unwrap();
        let wire = serde_json::to_value(request).unwrap();
        assert_eq!(wire["name"], "read_doc");
        assert_eq!(wire["arguments"], json!({ "documentId": "d1" }));

        let ok: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": { "content": { "title": "Compte rendu", "body": "Texte" } },
        }))
        .unwrap();
        assert_eq!(OBJECT.extract_name(&ok).as_deref(), Some("Compte rendu"));
        let missing: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": { "content": { "body": "Texte" } },
        }))
        .unwrap();
        assert_eq!(OBJECT.extract_name(&missing), None);
    }
}
