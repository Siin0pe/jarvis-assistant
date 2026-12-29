//! Real [`HttpConnector`] + `RmcpSession::next_event` against the fake MCP
//! server over Streamable HTTP (ADR-0151): calls `list_events` with
//! `{ "orderBy": "startTime" }`, reads `structuredContent.events`, never
//! answers an approval prompt, and fails closed on errors, cancellation or
//! another tool name.

use std::sync::Arc;

use jarvis_plugins::{HttpConnector, Offered, RegisteredServer, google_agenda_next_event};
use jarvis_protocol::{
    Lang, McpConnector, McpSession, NextEventRequest, Timestamp, ToolCall, ToolCallId, UpcomingItem,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::fake::{Behaviour, Endpoint, Fake, MetadataReply};
use super::{FollowingBrowser, MemoryVault, connection, known_client};

fn ms(iso: &str) -> u64 {
    let Ok(instant) = iso.parse::<jiff::Timestamp>() else {
        panic!("valid timestamp: {iso}");
    };
    let Ok(ms) = u64::try_from(instant.as_millisecond()) else {
        panic!("timestamp after epoch: {iso}");
    };
    ms
}

async fn agenda_session(
    behaviour: Behaviour,
) -> (Fake, Box<dyn McpSession>, jarvis_protocol::Connection) {
    let fake = Fake::start(Behaviour {
        registers_none: true,
        tools: vec![json!({
            "name": "list_events",
            "description": "Lists calendar events.",
            "inputSchema": { "type": "object", "properties": {} },
        })],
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
        scopes: vec!["https://www.googleapis.com/auth/calendar.events.readonly".to_owned()],
        parameters: vec![("access_type", "offline")],
        known_failures: &[],
        offered: Offered::default(),
        object_lookup: None,
        next_event: Some(google_agenda_next_event()),
        account: None,
    }]);
    let signed_in = connector.authorize(&conn, Lang::Fr).await;
    assert!(signed_in.is_ok(), "{signed_in:?}");
    let Ok(session) = connector.connect(&conn).await else {
        panic!("the fake refuses the connection");
    };
    (fake, session, conn)
}

fn approved_call(conn: &jarvis_protocol::Connection, request: &NextEventRequest) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("upcoming-1"),
        plugin_id: conn.id().owner(),
        tool: request.tool.to_owned(),
        arguments: request.arguments.clone(),
        decision: None,
        summary: None,
        label: None,
    }
}

#[tokio::test]
async fn reads_the_next_agenda_event_over_http() {
    let now = Timestamp::new(ms("2026-12-25T10:00:00Z"));
    let (_fake, session, conn) = agenda_session(Behaviour {
        metadata_tool: Some("list_events"),
        metadata: MetadataReply::Structured(json!({
            "events": [
                {
                    "summary": "Jour entier",
                    "status": "confirmed",
                    "start": { "date": "2026-12-25" }
                },
                {
                    "summary": "Point projet",
                    "status": "confirmed",
                    "start": { "dateTime": "2026-12-25T14:00:00Z" }
                }
            ]
        })),
        ..Behaviour::default()
    })
    .await;
    let request = session
        .next_event_request()
        .expect("Google Agenda offers next_event_request");
    assert_eq!(request.tool, "list_events");
    assert_eq!(request.arguments, json!({ "orderBy": "startTime" }));
    let call = approved_call(&conn, &request);
    assert_eq!(
        session
            .next_event(&call, now, CancellationToken::new())
            .await,
        Some(UpcomingItem {
            at_ms: Timestamp::new(ms("2026-12-25T14:00:00Z")),
            title: "Point projet".to_owned(),
        })
    );
    // Another tool name is refused without calling the server.
    let mut wrong_tool = call;
    wrong_tool.tool = "delete_event".to_owned();
    assert_eq!(
        session
            .next_event(&wrong_tool, now, CancellationToken::new())
            .await,
        None
    );
    session.stop().await;
}

#[tokio::test]
async fn returns_none_when_the_server_asks_approval_errors_or_is_cancelled() {
    let now = Timestamp::new(ms("2026-12-25T10:00:00Z"));
    // Server asks interactive approval: never answered in the background.
    let (fake, session, conn) = agenda_session(Behaviour {
        endpoint: Endpoint::AsksApproval,
        ..Behaviour::default()
    })
    .await;
    let request = session.next_event_request().expect("request");
    let call = approved_call(&conn, &request);
    assert_eq!(
        session
            .next_event(&call, now, CancellationToken::new())
            .await,
        None
    );
    assert_eq!(*fake.behaviour.lock().ran, [] as [serde_json::Value; 0]);
    session.stop().await;

    // Server returns an error result.
    let (_fake, session, conn) = agenda_session(Behaviour {
        metadata_tool: Some("list_events"),
        call_error: Some("quota exceeded"),
        metadata: MetadataReply::Structured(json!({
            "events": [{
                "summary": "Point",
                "start": { "dateTime": "2026-12-25T14:00:00Z" }
            }]
        })),
        ..Behaviour::default()
    })
    .await;
    let request = session.next_event_request().expect("request");
    let call = approved_call(&conn, &request);
    assert_eq!(
        session
            .next_event(&call, now, CancellationToken::new())
            .await,
        None
    );
    session.stop().await;

    // Cancelled mid-call.
    let (_fake, session, conn) = agenda_session(Behaviour {
        metadata_tool: Some("list_events"),
        metadata: MetadataReply::Hang,
        ..Behaviour::default()
    })
    .await;
    let cancel = CancellationToken::new();
    let soon = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        soon.cancel();
    });
    let request = session.next_event_request().expect("request");
    let call = approved_call(&conn, &request);
    assert_eq!(session.next_event(&call, now, cancel).await, None);
    session.stop().await;
}
