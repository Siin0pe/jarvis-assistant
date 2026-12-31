//! Real [`HttpConnector`] + `HomeLineSource` against the fake MCP server
//! over Streamable HTTP (ADR-0210): calls `list_events` with
//! `{ "orderBy": "startTime" }`, reads `structuredContent.events` as a
//! [`HomeLine`](jarvis_protocol::HomeLine), never answers an approval prompt,
//! and fails closed on errors, cancellation or another tool name.

use std::sync::Arc;

use jarvis_plugins::{HttpConnector, Offered, RegisteredServer, google_agenda_home_line};
use jarvis_protocol::{
    HomeLine, HomeLineRequest, Lang, Localized, McpConnector, McpSession, Timestamp, ToolCall,
    ToolCallId,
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

fn line(at: &str, title: &str, now: Timestamp) -> HomeLine {
    let at = Timestamp::new(ms(at));
    let local = |time: Timestamp| {
        let ms = i64::try_from(time.get()).ok()?;
        let time = jiff::Timestamp::from_millisecond(ms)
            .ok()?
            .to_zoned_datetime(jiff::tz::TimeZone::system());
        Some(time)
    };
    let lead = match (local(at), local(now)) {
        (Some(at), Some(now)) => {
            let format = if at.date() == now.date() {
                "%H:%M"
            } else {
                "%d/%m %H:%M"
            };
            Some(Localized::new(at.strftime(format).to_string()))
        }
        _ => None,
    };
    HomeLine {
        lead,
        text: Localized::new(title),
        until_ms: Some(at),
        open: None,
    }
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
        offered: Offered::default(),
        object_lookup: None,
        cards: None,
        home_line: Some(google_agenda_home_line()),
        account: None,
    }]);
    let signed_in = connector.authorize(&conn, Lang::Fr).await;
    assert!(signed_in.is_ok(), "{signed_in:?}");
    let Ok(session) = connector.connect(&conn).await else {
        panic!("the fake refuses the connection");
    };
    (fake, session, conn)
}

fn approved_call(conn: &jarvis_protocol::Connection, request: &HomeLineRequest) -> ToolCall {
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
    let source = session
        .home_line_source()
        .expect("Google Agenda offers a home line source");
    let request = source.request().expect("Google Agenda offers a request");
    assert_eq!(request.tool, "list_events");
    assert_eq!(request.arguments, json!({ "orderBy": "startTime" }));
    let call = approved_call(&conn, &request);
    assert_eq!(
        source.line(&call, now, CancellationToken::new()).await,
        Some(line("2026-12-25T14:00:00Z", "Point projet", now))
    );
    // Another tool name is refused without calling the server.
    let mut wrong_tool = call;
    wrong_tool.tool = "delete_event".to_owned();
    assert_eq!(
        source
            .line(&wrong_tool, now, CancellationToken::new())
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
    let source = session.home_line_source().expect("source");
    let request = source.request().expect("request");
    let call = approved_call(&conn, &request);
    assert_eq!(
        source.line(&call, now, CancellationToken::new()).await,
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
    let source = session.home_line_source().expect("source");
    let request = source.request().expect("request");
    let call = approved_call(&conn, &request);
    assert_eq!(
        source.line(&call, now, CancellationToken::new()).await,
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
    let source = session.home_line_source().expect("source");
    let request = source.request().expect("request");
    let call = approved_call(&conn, &request);
    assert_eq!(source.line(&call, now, cancel).await, None);
    session.stop().await;
}
