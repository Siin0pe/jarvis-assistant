use jarvis_protocol::{PluginId, ToolCall, ToolCallId, TurnId};
use rmcp::model::{CallToolResult, Tool};

use super::{OBJECT, OFFERED, Value, json};

fn raw_tool(name: &str, properties: &Value) -> Tool {
    serde_json::from_value(json!({
        "name": name,
        "description": "Google's.",
        "inputSchema": { "type": "object", "properties": properties },
    }))
    .expect("valid tool")
}

#[test]
fn offers_the_two_reads_and_the_two_translated_actions_only() {
    let offered = OFFERED.apply(vec![
        raw_tool(
            "read_presentation",
            &json!({ "presentationId": {}, "fields": {}, "commentsIncluded": {} }),
        ),
        raw_tool(
            "read_slide_page",
            &json!({ "presentationId": {}, "pageId": {}, "fields": {}, "commentsIncluded": {} }),
        ),
        raw_tool("read_slide_page_thumbnail", &json!({})),
        raw_tool(
            "update_presentation",
            &json!({ "presentationId": {}, "requests": {} }),
        ),
        raw_tool("a_tool_google_adds_later", &json!({})),
    ]);
    let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "read_presentation",
            "read_slide_page",
            "replace_in_slides",
            "add_slide",
        ]
    );
    let properties = |index: usize| -> Vec<String> {
        let mut keys: Vec<String> = offered[index].input_schema["properties"]
            .as_object()
            .expect("properties")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(properties(0), ["fields", "presentationId"]);
    assert_eq!(properties(1), ["pageId", "presentationId"]);
    assert!(OFFERED.is_target("update_presentation"));
}

#[test]
fn replacing_sends_one_request_that_matches_case() {
    let replace = OFFERED
        .translate(
            "replace_in_slides",
            &json!({ "presentationId": "p-1", "find": "2025", "replace": "2026" }),
        )
        .expect("replace_in_slides is translated")
        .expect("valid replace");
    assert_eq!(replace.tool, "update_presentation");
    assert_eq!(
        Value::Object(replace.arguments),
        json!({
            "presentationId": "p-1",
            "requests": [{
                "replaceAllText": {
                    "containsText": { "text": "2025", "matchCase": true },
                    "replaceText": "2026",
                },
            }],
        })
    );
}

#[test]
fn a_slide_and_its_two_texts_go_in_one_call() {
    let arguments = json!({ "presentationId": "p-1", "title": "Bilan", "text": "Un\nDeux" });
    let added = OFFERED
        .translate("add_slide", &arguments)
        .expect("add_slide is translated")
        .expect("a valid slide");
    assert_eq!(added.tool, "update_presentation");
    let sent = Value::Object(added.arguments);
    let id = |pointer: &str| {
        sent.pointer(pointer)
            .and_then(Value::as_str)
            .expect("an object id")
            .to_owned()
    };
    let title = id("/requests/0/createSlide/placeholderIdMappings/0/objectId");
    let body = id("/requests/0/createSlide/placeholderIdMappings/1/objectId");
    assert_ne!(title, body);
    for object in [&title, &body] {
        assert!((5..=50).contains(&object.len()), "{object}");
        assert!(
            object
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'),
            "{object}"
        );
    }
    assert_eq!(
        sent,
        json!({
            "presentationId": "p-1",
            "requests": [
                {
                    "createSlide": {
                        "slideLayoutReference": { "predefinedLayout": "TITLE_AND_BODY" },
                        "placeholderIdMappings": [
                            {
                                "layoutPlaceholder": { "type": "TITLE", "index": 0 },
                                "objectId": title,
                            },
                            {
                                "layoutPlaceholder": { "type": "BODY", "index": 0 },
                                "objectId": body,
                            },
                        ],
                    },
                },
                { "insertText": { "objectId": title, "text": "Bilan" } },
                { "insertText": { "objectId": body, "text": "Un\nDeux" } },
            ],
        })
    );
}

#[test]
fn arguments_that_would_show_as_nothing_or_hold_more_are_not_translated() {
    for (tool, bad) in [
        (
            "replace_in_slides",
            json!({ "presentationId": " ", "find": "a", "replace": "b" }),
        ),
        (
            "replace_in_slides",
            json!({ "presentationId": "p", "find": " ", "replace": "" }),
        ),
        (
            "replace_in_slides",
            json!({ "presentationId": "p", "find": "a", "replace": "\n" }),
        ),
        (
            "replace_in_slides",
            json!({ "presentationId": "p", "find": "a", "replace": "b", "matchCase": false }),
        ),
        (
            "replace_in_slides",
            json!({ "presentationId": "p", "find": "a\nPar : b", "replace": "" }),
        ),
        (
            "add_slide",
            json!({ "presentationId": "p", "title": "", "text": "a" }),
        ),
        (
            "add_slide",
            json!({ "presentationId": "p", "title": "a", "text": " " }),
        ),
        (
            "add_slide",
            json!({ "presentationId": "p", "title": "a\nTexte : b", "text": "c" }),
        ),
        (
            "add_slide",
            json!({ "presentationId": "p", "title": "a", "text": "b", "layout": "BLANK" }),
        ),
    ] {
        let translated = OFFERED.translate(tool, &bad).expect("a translated action");
        assert!(translated.is_err(), "{tool}: {bad}");
    }
}

#[test]
fn reads_the_title_alone_before_each_change() {
    for tool in ["replace_in_slides", "add_slide"] {
        assert_eq!(OBJECT.lookup_tool_for(tool), Some("read_presentation"));
    }
    assert_eq!(OBJECT.lookup_tool_for("read_slide_page"), None);

    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new("mcp:slides"),
        tool: "add_slide".to_owned(),
        arguments: json!({ "presentationId": "p1", "title": "a", "text": "b" }),
        decision: None,
        summary: None,
        label: None,
    };
    let request = OBJECT
        .request(&TurnId::new("t1"), &call)
        .expect("a request");
    let wire = serde_json::to_value(request).expect("serializable");
    assert_eq!(wire["name"], "read_presentation");
    assert_eq!(
        wire["arguments"],
        json!({ "presentationId": "p1", "fields": ["title"] })
    );

    let answer = |content: Value| -> CallToolResult {
        serde_json::from_value(json!({ "content": [], "structuredContent": content }))
            .expect("a result")
    };
    let named = answer(json!({ "content": { "title": "Bilan 2026" } }));
    assert_eq!(OBJECT.extract_name(&named).as_deref(), Some("Bilan 2026"));
    assert_eq!(OBJECT.extract_name(&answer(json!({ "content": {} }))), None);
}
