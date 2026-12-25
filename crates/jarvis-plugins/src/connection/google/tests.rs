use rmcp::model::Tool;
use serde_json::json;

use super::*;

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
    for (server, own) in servers
        .iter()
        .zip(["auth/calendar.", "auth/gmail.", "auth/drive."])
    {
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
fn drive_offers_only_the_nine_tools_and_the_arguments_the_card_can_show() {
    let tool = |name: &str, properties: serde_json::Value| -> Tool {
        serde_json::from_value(json!({
            "name": name,
            "description": "Google's.",
            "inputSchema": { "type": "object", "properties": properties },
        }))
        .expect("a tool")
    };

    let all = vec![
        tool(
            "search_files",
            json!({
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
        tool("list_recent_files", json!({ "pageSize": {} })),
        tool("get_file_metadata", json!({ "fileId": {} })),
        tool("read_file_content", json!({ "fileId": {} })),
        tool(
            "create_file",
            json!({
                "title": {},
                "textContent": {},
                "contentMimeType": {},
                "mimeType": {},
                "base64Content": {},
                "parentId": {},
                "disableConversionToGoogleType": {},
            }),
        ),
        tool(
            "copy_file",
            json!({ "fileId": {}, "title": {}, "parentId": {}, "pregeneratedId": {} }),
        ),
        tool(
            "update_file",
            json!({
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
        tool(
            "share_file",
            json!({
                "fileId": {},
                "emailAddress": {},
                "role": {},
                "chatSpaceId": {},
                "permissionId": {},
                "expirationTime": {},
            }),
        ),
        tool("trash_file", json!({ "fileId": {} })),
        tool("download_file_content", json!({})),
        tool("upload_file_revision", json!({})),
        tool("request_access", json!({})),
        tool("add_comment_reply", json!({})),
        tool("resolve_comment_thread", json!({})),
        tool("get_file_permissions", json!({})),
        tool("list_file_revisions", json!({})),
        tool("list_shared_drives", json!({})),
        tool("get_shared_drive_metadata", json!({})),
    ];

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

    assert_eq!(
        DRIVE.unshown("create_file", &json!({ "title": "a", "parentId": "p1" })),
        Some("parentId")
    );
    assert_eq!(
        DRIVE.unshown(
            "share_file",
            &json!({ "fileId": "f1", "permissionId": "anyoneWithLink", "role": "reader" })
        ),
        Some("permissionId")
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
    // Agenda and Gmail are unchanged.
    assert_eq!(servers(None)[0].object_lookup, None);
    assert_eq!(servers(None)[1].object_lookup, None);
}
