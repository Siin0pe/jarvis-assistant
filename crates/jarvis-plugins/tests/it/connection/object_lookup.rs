//! Real [`HttpConnector`] + `RmcpSession::object` against the fake MCP server
//! over Streamable HTTP (ADR-0145): reads `structuredContent.title`, fails
//! closed on errors, missing fields or cancellation, and skips non-lookup
//! tools.

use std::sync::Arc;

use jarvis_plugins::{HttpConnector, ObjectLookup, Offered, RegisteredServer};
use jarvis_protocol::{
    CallObject, Lang, McpConnector, McpSession, ObjectKind, ObjectTool, ToolCall, ToolCallId,
    TurnId,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::fake::{Behaviour, Fake, MetadataReply};
use super::{FollowingBrowser, MemoryVault, connection, known_client};

const DRIVE_LOOKUP: ObjectLookup = ObjectLookup {
    tools: &["copy_file", "update_file", "share_file", "trash_file"],
    lookup_tool: "get_file_metadata",
    kind: ObjectKind::File,
    id_arg: "fileId",
    fields: &[],
    name_pointer: "/title",
};

async fn drive_session(
    behaviour: Behaviour,
) -> (Fake, Box<dyn McpSession>, jarvis_protocol::Connection) {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        ..behaviour
    })
    .await;
    let conn = connection(&fake);
    let Ok(origin) = reqwest::Url::parse(&fake.base) else {
        panic!("the fake's address is not an origin");
    };
    let connector = HttpConnector::new(
        Arc::new(MemoryVault::default()),
        Arc::new(FollowingBrowser::default()),
    )
    .with_registered(vec![RegisteredServer {
        origin,
        client: Some(known_client()),
        scopes: vec!["https://www.googleapis.com/auth/drive.readonly".to_owned()],
        parameters: vec![("access_type", "offline")],
        offered: Offered::default(),
        object_lookup: Some(DRIVE_LOOKUP),
        cards: None,
        home_line: None,
        account: None,
    }]);
    let signed_in = connector.authorize(&conn, Lang::Fr).await;
    assert!(signed_in.is_ok(), "{signed_in:?}");
    let Ok(session) = connector.connect(&conn).await else {
        panic!("the fake refuses the connection");
    };
    (fake, session, conn)
}

fn tool_call(conn: &jarvis_protocol::Connection, tool: &str, args: serde_json::Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: conn.id().owner(),
        tool: tool.to_owned(),
        arguments: args,
        decision: None,
        summary: None,
        label: None,
    }
}

#[tokio::test]
async fn reads_the_file_title_from_structured_content_over_http() {
    let (fake, session, conn) = drive_session(Behaviour {
        metadata: MetadataReply::Structured(json!({ "title": "Contrat.pdf" })),
        ..Behaviour::default()
    })
    .await;
    let trash = tool_call(&conn, "trash_file", json!({ "fileId": "file-1" }));
    assert_eq!(
        session.object_tool(&trash),
        Some(ObjectTool {
            name: "get_file_metadata".to_owned(),
            kind: ObjectKind::File,
        })
    );
    assert_eq!(
        session
            .object(&TurnId::new("t1"), &trash, CancellationToken::new())
            .await,
        CallObject::Named("Contrat.pdf".to_owned())
    );
    // Non-lookup tools need no call to Google.
    let create = tool_call(&conn, "create_file", json!({ "title": "Note.txt" }));
    assert_eq!(session.object_tool(&create), None);
    assert_eq!(
        session
            .object(&TurnId::new("t1"), &create, CancellationToken::new())
            .await,
        CallObject::Unneeded
    );
    assert_eq!(*fake.behaviour.lock().ran, [] as [serde_json::Value; 0]);
    session.stop().await;
}

#[tokio::test]
async fn returns_unknown_when_metadata_fails_lacks_title_or_is_cancelled() {
    let (_fake, session, conn) = drive_session(Behaviour {
        metadata: MetadataReply::Structured(json!({ "mimeType": "application/pdf" })),
        ..Behaviour::default()
    })
    .await;
    let trash = tool_call(&conn, "trash_file", json!({ "fileId": "file-1" }));
    assert_eq!(
        session
            .object(&TurnId::new("t1"), &trash, CancellationToken::new())
            .await,
        CallObject::Unknown
    );
    session.stop().await;

    let (_fake, session, conn) = drive_session(Behaviour {
        metadata: MetadataReply::Hang,
        ..Behaviour::default()
    })
    .await;
    let cancel = CancellationToken::new();
    let cancel_soon = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        cancel_soon.cancel();
    });
    let trash = tool_call(&conn, "trash_file", json!({ "fileId": "file-1" }));
    assert_eq!(
        session.object(&TurnId::new("t1"), &trash, cancel).await,
        CallObject::Unknown
    );
    session.stop().await;
}
