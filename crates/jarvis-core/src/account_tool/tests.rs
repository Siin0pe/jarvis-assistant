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
        ("gmail", CatalogueId::new("gmail")),
        ("google_calendar", CatalogueId::new("google_calendar")),
        ("google_drive", CatalogueId::new("google_drive")),
        ("google_sheets", CatalogueId::new("google_sheets")),
        ("google_docs", CatalogueId::new("google_docs")),
        ("google_slides", CatalogueId::new("google_slides")),
        ("outlook", CatalogueId::new("outlook")),
        ("outlook_calendar", CatalogueId::new("outlook_calendar")),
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
            check(
                &call(CORE_PLUGIN, arguments.clone()),
                &jarvis_protocol::mock::known_services(),
            )
            .is_err(),
            "{arguments}"
        );
    }
}

#[test]
fn an_unknown_account_lists_the_accounts_it_takes() {
    let err = check(
        &call(CORE_PLUGIN, json!({ "account": "yahoo" })),
        &jarvis_protocol::mock::known_services(),
    )
    .unwrap_err();
    for id in [
        "gmail",
        "google_calendar",
        "google_drive",
        "google_sheets",
        "google_docs",
        "google_slides",
        "outlook",
        "outlook_calendar",
    ] {
        assert!(err.contains(id), "{id} in {err}");
    }
}

#[test]
fn the_schema_lists_the_accounts_as_the_arguments_read_them() {
    let known = jarvis_protocol::mock::known_services();
    let accounts: Vec<CatalogueId> = known.entries().map(|entry| entry.id.clone()).collect();
    let schema = spec(&accounts).input_schema;
    let listed = schema["properties"]["account"]["enum"]
        .as_array()
        .expect("the accounts");
    assert_eq!(listed.len(), 8);
    for named in listed {
        let call = call(CORE_PLUGIN, json!({ "account": named }));
        assert_eq!(check(&call, &known), Ok(()), "{named}");
    }
}

#[test]
fn another_plugins_tool_of_the_same_name_is_not_the_cores() {
    let other = call("jarvis.other", json!({ "id": 3 }));
    assert!(!is_link(&other));
    assert_eq!(
        check(&other, &jarvis_protocol::mock::known_services()),
        Ok(())
    );
}

#[test]
fn an_account_already_linked_gets_no_card() {
    let agenda = LinkableAccount {
        id: CatalogueId::new("google_calendar"),
        name: ConnectionText::new("Google Agenda").expect("a name"),
        recorded: false,
        mailbox: false,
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
