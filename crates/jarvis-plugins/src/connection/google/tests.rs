use std::collections::HashSet;

use rmcp::model::Tool;
use serde_json::{Value, json};

use super::{AGENDA, DRIVE, GMAIL, Offered, SERVERS, SHEETS, client, docs, servers, slides};

fn drive_tool(name: &str, properties: &Value) -> Tool {
    let Ok(tool) = serde_json::from_value(json!({
        "name": name,
        "description": "Google's.",
        "inputSchema": { "type": "object", "properties": properties },
    })) else {
        panic!("valid tool schema for {name}");
    };
    tool
}

#[test]
fn half_a_client_or_an_empty_one_is_none() {
    assert!(client(Some("id"), Some("secret")).is_some());
    assert_eq!(client(Some("id"), None), None);
    assert_eq!(client(None, Some("secret")), None);
    assert_eq!(client(Some(""), Some("")), None);
}

#[test]
fn each_server_asks_only_its_own_rights() {
    let servers = servers(None);
    assert_eq!(servers.len(), SERVERS.len());
    for (server, own) in servers.iter().zip([
        "auth/calendar.",
        "auth/gmail.",
        "auth/drive.",
        "auth/spreadsheets",
        "auth/documents",
        "auth/presentations",
    ]) {
        assert!(server.scopes.iter().all(|scope| scope.contains(own)));
    }
    assert_eq!(
        servers[2].scopes,
        [
            "https://www.googleapis.com/auth/drive.readonly",
            "https://www.googleapis.com/auth/drive.file",
        ]
    );
}

#[test]
fn drive_offers_only_the_nine_tools() {
    let all = [
        "search_files",
        "list_recent_files",
        "get_file_metadata",
        "read_file_content",
        "create_file",
        "copy_file",
        "update_file",
        "share_file",
        "trash_file",
        "download_file_content",
        "upload_file_revision",
        "request_access",
        "add_comment_reply",
        "resolve_comment_thread",
        "get_file_permissions",
        "list_file_revisions",
        "list_shared_drives",
        "get_shared_drive_metadata",
    ]
    .into_iter()
    .map(|name| drive_tool(name, &json!({})))
    .collect();

    let offered = DRIVE.apply(all);
    let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "search_files",
            "list_recent_files",
            "get_file_metadata",
            "read_file_content",
            "create_file",
            "copy_file",
            "update_file",
            "share_file",
            "trash_file",
        ]
    );
}

#[test]
fn no_google_server_offers_a_tool_it_does_not_know() {
    for server in &SERVERS {
        let offered = server
            .offered
            .apply(vec![drive_tool("a_tool_google_adds_later", &json!({}))]);
        assert!(offered.is_empty(), "{}: {offered:?}", server.origin);
    }
}

#[test]
fn agenda_and_gmail_leave_out_what_no_card_could_show() {
    let offers = |offered: Offered, name: &str| {
        !offered.apply(vec![drive_tool(name, &json!({}))]).is_empty()
    };
    assert!(offers(AGENDA, "create_event"));
    assert!(!offers(AGENDA, "delete_event"));
    assert!(offers(GMAIL, "send_message"));
    assert!(!offers(GMAIL, "reply"));
    assert!(!offers(GMAIL, "apply_sensitive_thread_label"));
}

#[test]
fn drive_keeps_only_the_allowed_arguments_on_its_tools() {
    let tools = vec![
        drive_tool(
            "search_files",
            &json!({
                "query": {},
                "pageSize": {},
                "orderBy": {},
                "pageToken": {},
                "excludeContentSnippets": {},
                "snippetVerbosity": {},
                "includeRichMetadata": {},
                "includeExternalityState": {},
            }),
        ),
        drive_tool(
            "create_file",
            &json!({
                "title": {},
                "textContent": {},
                "contentMimeType": {},
                "mimeType": {},
                "base64Content": {},
                "parentId": {},
                "pregeneratedId": {},
                "disableConversionToGoogleType": {},
            }),
        ),
        drive_tool(
            "copy_file",
            &json!({ "fileId": {}, "title": {}, "parentId": {}, "pregeneratedId": {} }),
        ),
        drive_tool(
            "update_file",
            &json!({
                "fileId": {},
                "title": {},
                "description": {},
                "starred": {},
                "parentId": {},
                "readOnly": {},
                "readOnlyReason": {},
                "folderColorRgb": {},
                "upsertAppProperties": {},
                "removeAppProperties": {},
            }),
        ),
        drive_tool(
            "share_file",
            &json!({
                "fileId": {},
                "emailAddress": {},
                "role": {},
                "chatSpaceId": {},
                "permissionId": {},
                "expirationTime": {},
            }),
        ),
    ];

    let offered = DRIVE.apply(tools);
    let props = |name: &str| -> Vec<String> {
        let mut keys: Vec<String> = offered
            .iter()
            .find(|tool| tool.name == name)
            .expect(name)
            .input_schema["properties"]
            .as_object()
            .expect("properties")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(props("search_files"), ["orderBy", "pageSize", "query"]);
    assert_eq!(
        props("create_file"),
        ["contentMimeType", "textContent", "title"]
    );
    assert_eq!(props("copy_file"), ["fileId", "title"]);
    assert_eq!(
        props("update_file"),
        ["description", "fileId", "starred", "title"]
    );
    assert_eq!(props("share_file"), ["emailAddress", "fileId", "role"]);
}

#[test]
fn drive_blocks_arguments_the_card_cannot_show() {
    assert_eq!(
        DRIVE.unshown("create_file", &json!({ "title": "a", "parentId": "p1" })),
        Some("parentId")
    );
    assert_eq!(
        DRIVE.unshown(
            "create_file",
            &json!({ "title": "a", "pregeneratedId": "g1" })
        ),
        Some("pregeneratedId")
    );
    assert_eq!(
        DRIVE.unshown(
            "share_file",
            &json!({ "fileId": "f1", "permissionId": "anyoneWithLink", "role": "reader" })
        ),
        Some("permissionId")
    );
    assert_eq!(
        DRIVE.unshown(
            "share_file",
            &json!({ "fileId": "f1", "chatSpaceId": "spaces/1", "role": "reader" })
        ),
        Some("chatSpaceId")
    );
    assert_eq!(
        DRIVE.unshown("update_file", &json!({ "fileId": "f1", "parentId": "p2" })),
        Some("parentId")
    );
    assert_eq!(
        DRIVE.unshown("copy_file", &json!({ "fileId": "f1", "parentId": "p2" })),
        Some("parentId")
    );
}

#[test]
fn drive_reads_the_file_title_for_the_four_id_change_tools() {
    let drive = &servers(None)[2];
    let lookup = drive.object_lookup.expect("Drive looks up titles");
    assert_eq!(lookup.lookup_tool, "get_file_metadata");
    for tool in ["copy_file", "update_file", "share_file", "trash_file"] {
        assert_eq!(lookup.lookup_tool_for(tool), Some("get_file_metadata"));
    }
    for tool in [
        "search_files",
        "list_recent_files",
        "get_file_metadata",
        "read_file_content",
        "create_file",
    ] {
        assert_eq!(lookup.lookup_tool_for(tool), None);
    }
    // Agenda and Gmail have no object lookup.
    assert_eq!(servers(None)[0].object_lookup, None);
    assert_eq!(servers(None)[1].object_lookup, None);
}

#[test]
fn only_agenda_reads_its_next_event_without_the_model() {
    let list = servers(None);
    assert!(list[0].next_event.is_some());
    for server in &list[1..] {
        assert!(server.next_event.is_none());
    }
}

#[test]
fn sheets_asks_only_the_spreadsheets_right() {
    assert_eq!(
        servers(None)[3].scopes,
        ["https://www.googleapis.com/auth/spreadsheets"]
    );
}

#[test]
fn sheets_offers_only_the_six_simple_tools() {
    let all = [
        "get_spreadsheet",
        "get_values",
        "update_spreadsheet",
        "update_values",
        "update_formulas",
        "insert_dimension",
        "copy_sheet_to_another_spreadsheet",
        "batch_clear_values",
        "append_values",
        "a_tool_google_adds_later",
    ]
    .into_iter()
    .map(|name| drive_tool(name, &json!({})))
    .collect();

    let offered = SHEETS.apply(all);
    let names: Vec<&str> = offered.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(
        names,
        [
            "get_spreadsheet",
            "get_values",
            "update_values",
            "update_formulas",
            "batch_clear_values",
            "append_values",
        ]
    );
}

#[test]
fn a_spreadsheets_cells_are_not_read_through_its_description() {
    for argument in ["includeGridData", "ranges", "fields", "commentsIncluded"] {
        let mut arguments = json!({ "spreadsheetId": "s1" });
        arguments[argument] = json!(true);
        assert_eq!(
            SHEETS.unshown("get_spreadsheet", &arguments),
            Some(argument)
        );
    }
}

#[test]
fn sheets_reads_the_title_for_the_four_change_tools() {
    let sheets = &servers(None)[3];
    let lookup = sheets.object_lookup.expect("Sheets looks up titles");
    for tool in [
        "append_values",
        "update_values",
        "update_formulas",
        "batch_clear_values",
    ] {
        assert_eq!(lookup.lookup_tool_for(tool), Some("get_spreadsheet"));
    }
    for tool in ["get_spreadsheet", "get_values"] {
        assert_eq!(lookup.lookup_tool_for(tool), None);
    }
}

#[test]
fn docs_asks_only_the_documents_right() {
    assert_eq!(
        servers(None)[4].scopes,
        ["https://www.googleapis.com/auth/documents"]
    );
}

#[test]
fn slides_asks_only_the_presentations_right() {
    assert_eq!(
        servers(None)[5].scopes,
        ["https://www.googleapis.com/auth/presentations"]
    );
}

#[test]
fn offered_tool_names_are_unique_across_all_google_services() {
    let raw: &[(&[&str], Offered)] = &[
        (
            &[
                "get_event",
                "list_calendars",
                "list_events",
                "search_events",
                "suggest_time",
                "create_event",
                "update_event",
                "respond_to_event",
                "delete_event",
            ],
            AGENDA,
        ),
        (
            &[
                "get_message",
                "get_thread",
                "search_threads",
                "get_draft",
                "list_drafts",
                "list_labels",
                "list_filters",
                "create_draft",
                "update_draft",
                "send_message",
                "forward",
                "reply",
                "create_label",
                "create_filter",
                "mark_as_spam",
                "trash_message",
                "trash_thread",
                "apply_sensitive_thread_label",
                "apply_sensitive_message_label",
            ],
            GMAIL,
        ),
        (
            &[
                "search_files",
                "list_recent_files",
                "get_file_metadata",
                "read_file_content",
                "create_file",
                "copy_file",
                "update_file",
                "share_file",
                "trash_file",
            ],
            DRIVE,
        ),
        (
            &[
                "get_spreadsheet",
                "get_values",
                "append_values",
                "update_values",
                "update_formulas",
                "batch_clear_values",
                "update_spreadsheet",
            ],
            SHEETS,
        ),
        (&["read_doc", "update_doc"], docs::OFFERED),
        (
            &[
                "read_presentation",
                "read_slide_page",
                "read_slide_page_thumbnail",
                "update_presentation",
            ],
            slides::OFFERED,
        ),
    ];
    let mut seen = HashSet::new();
    for &(names, offered) in raw {
        let tools = names.iter().map(|&n| drive_tool(n, &json!({}))).collect();
        for tool in offered.apply(tools) {
            assert!(
                seen.insert(tool.name.into_owned()),
                "duplicate offered tool name"
            );
        }
    }
}
