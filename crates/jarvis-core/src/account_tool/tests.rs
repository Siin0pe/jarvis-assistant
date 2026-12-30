use jarvis_protocol::{ConnectionText, PluginId, ToolCallId};
use serde_json::Value;

use super::*;

fn call(plugin: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(plugin),
        tool: CONNECTIONS_LINK.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

#[test]
fn takes_an_account_of_the_catalogue_and_nothing_else() {
    for (named, id) in [
        ("gmail", CatalogueId::Gmail),
        ("google_calendar", CatalogueId::GoogleCalendar),
        ("google_drive", CatalogueId::GoogleDrive),
        ("google_sheets", CatalogueId::GoogleSheets),
        ("google_docs", CatalogueId::GoogleDocs),
        ("google_slides", CatalogueId::GoogleSlides),
        ("outlook", CatalogueId::Outlook),
        ("outlook_calendar", CatalogueId::OutlookCalendar),
    ] {
        let call = call(CORE_PLUGIN, json!({ "account": named }));
        assert_eq!(account(&call), Ok(id));
    }
    for arguments in [
        json!({}),
        json!({ "account": "yahoo" }),
        json!({ "account": "https://mcp.example.com/mcp" }),
        json!({ "account": "gmail", "url": "https://mcp.example.com/mcp" }),
    ] {
        assert!(
            check(&call(CORE_PLUGIN, arguments.clone())).is_err(),
            "{arguments}"
        );
    }
}

#[test]
fn the_schema_lists_the_accounts_as_the_arguments_read_them() {
    let schema = spec().input_schema;
    let listed = schema["properties"]["account"]["enum"]
        .as_array()
        .expect("the accounts");
    assert_eq!(listed.len(), 8);
    for named in listed {
        let call = call(CORE_PLUGIN, json!({ "account": named }));
        assert_eq!(check(&call), Ok(()), "{named}");
    }
}

#[test]
fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
    let other = call("jarvis.other", json!({ "id": 3 }));
    assert!(!is_link(&other));
    assert_eq!(check(&other), Ok(()));
}

#[test]
fn an_account_already_linked_gets_no_card() {
    let agenda = LinkableAccount {
        id: CatalogueId::GoogleCalendar,
        name: ConnectionText::new("Google Agenda").expect("a name"),
        recorded: false,
    };
    let calls = vec![
        (
            "m1".to_owned(),
            call(CORE_PLUGIN, json!({ "account": "gmail" })),
        ),
        (
            "m2".to_owned(),
            call(CORE_PLUGIN, json!({ "account": "google_calendar" })),
        ),
        // Unreadable: the gate refuses it with its reason.
        ("m3".to_owned(), call(CORE_PLUGIN, json!({}))),
    ];
    let (run, linked) = split_linked(calls, &[agenda], false);
    let run: Vec<&str> = run.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(run, ["m2", "m3"]);
    assert_eq!(
        linked,
        [ChatMessage::Tool {
            call_id: "m1".to_owned(),
            text: NOT_LINKABLE.to_owned()
        }]
    );
}
