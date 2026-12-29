//! Outlook Calendar against the fake Microsoft of `microsoft.rs` (ADR-0189).

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;

use jarvis_plugins::{Browser, HttpConnector};
use jarvis_protocol::connection::outlook;
use jarvis_protocol::{
    ConnectError, Connection, ConnectionId, ConnectionText, ConnectionUrl, Lang, McpConnector,
    McpSession, ToolOutcome, ToolResult,
};
use serde_json::{Value, json};

use super::microsoft::{Fake, call, mailbox, text};
use super::{FollowingBrowser, IdleBrowser, MemoryVault};

fn calendar() -> Connection {
    Connection::Online {
        id: ConnectionId::new("outlook-cal-1"),
        name: ConnectionText::new("Agenda Outlook").unwrap(),
        url: ConnectionUrl::parse(outlook::CALENDAR_URL).unwrap(),
        publisher: None,
    }
}

/// A calendar signed in and connected on a fake Microsoft, its events listed:
/// the listing and the id of its event.
async fn listed_calendar() -> (Fake, Box<dyn McpSession>, ToolResult, String) {
    let fake = Fake::start().await;
    let vault = Arc::new(MemoryVault::default());
    let browser = Arc::new(FollowingBrowser::default());
    let connector = fake.connector(&vault, Arc::clone(&browser) as Arc<dyn Browser>);
    assert_eq!(
        connector.connect(&calendar()).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );

    connector.authorize(&calendar(), Lang::Fr).await.unwrap();
    let page = browser.0.lock().clone().remove(0);
    assert!(page.contains("Calendars.ReadWrite"), "{page}");
    assert!(!page.contains("Mail.ReadWrite"), "{page}");
    assert!(!page.contains("resource="), "{page}");

    let session = connector.connect(&calendar()).await.unwrap();
    let names: Vec<_> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, outlook::CALENDAR_OFFERED);

    let listed = call(
        session.as_ref(),
        outlook::LIST_EVENTS,
        json!({
            "start": "2026-12-30T00:00:00+01:00",
            "end": "2026-12-31T00:00:00+01:00",
            "count": 5,
        }),
    )
    .await;
    let parsed: Value = serde_json::from_str(text(&listed)).unwrap();
    let id = parsed["events"][0]["id"].as_str().unwrap().to_owned();
    (fake, session, listed, id)
}

#[tokio::test]
async fn calendar_signs_in_separately_and_lists_and_reads_events() {
    let (fake, session, listed, id) = listed_calendar().await;
    assert_eq!(listed.outcome, ToolOutcome::Done, "{listed:?}");
    let view = &fake.requests("GET /v1.0/me/calendarView?")[0];
    assert!(
        view.line.contains("startDateTime=2026-12-29T23%3A00%3A00Z"),
        "{}",
        view.line
    );
    assert!(view.line.contains("%24top=5"), "{}", view.line);

    let parsed: Value = serde_json::from_str(text(&listed)).unwrap();
    assert_eq!(parsed["more"], false);
    let name = &listed.names.as_ref().unwrap()[&id];
    assert!(name.starts_with("Team sync ("), "{name}");
    assert!(id.starts_with('e'), "{id}");
    assert!(id.bytes().all(|byte| byte.is_ascii_alphanumeric()), "{id}");

    let read = call(
        session.as_ref(),
        outlook::GET_EVENT,
        json!({ "eventId": id }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    assert!(
        text(&read).contains("Bring the quarterly notes"),
        "{read:?}"
    );
    let got = &fake.requests("GET /v1.0/me/events/")[0];
    assert!(
        got.line.contains("/events/AAMk=%2F..%2F_ev1?"),
        "{}",
        got.line
    );
    assert!(got.head.contains("outlook.body-content-type=\"text\""));

    session.stop().await;
}

#[tokio::test]
async fn calendar_creates_an_event_with_its_guests_and_names_it() {
    let (fake, session, _listed, _id) = listed_calendar().await;
    let created = call(
        session.as_ref(),
        outlook::CREATE_EVENT,
        json!({
            "subject": "Dentist",
            "start": "2026-12-30T14:00:00+01:00",
            "end": "2026-12-30T15:00:00+01:00",
            "location": "Clinic",
            "body": "Annual check",
            "attendees": ["alex@example.com"],
        }),
    )
    .await;
    assert_eq!(created.outcome, ToolOutcome::Done, "{created:?}");
    let card: Vec<_> = created.names.iter().flatten().collect();
    assert!(card[0].1.starts_with("Dentist ("), "{card:?}");
    let posted: Value =
        serde_json::from_str(&fake.requests("POST /v1.0/me/events ")[0].body).unwrap();
    assert_eq!(posted["subject"], "Dentist");
    assert_eq!(
        posted["start"],
        json!({ "dateTime": "2026-12-30T13:00:00", "timeZone": "UTC" })
    );
    assert_eq!(
        posted["end"],
        json!({ "dateTime": "2026-12-30T14:00:00", "timeZone": "UTC" })
    );
    assert_eq!(posted["location"], json!({ "displayName": "Clinic" }));
    assert_eq!(
        posted["body"],
        json!({ "contentType": "Text", "content": "Annual check" })
    );
    assert_eq!(
        posted["attendees"],
        json!([{ "emailAddress": { "address": "alex@example.com" }, "type": "required" }])
    );

    session.stop().await;
}

#[tokio::test]
async fn calendar_changes_only_the_fields_given_of_a_listed_event() {
    let (fake, session, _listed, id) = listed_calendar().await;
    let updated = call(
        session.as_ref(),
        outlook::UPDATE_EVENT,
        json!({ "eventId": id, "subject": "Team sync (moved)", "location": "Room B" }),
    )
    .await;
    assert_eq!(updated.outcome, ToolOutcome::Done, "{updated:?}");
    let patched: Value =
        serde_json::from_str(&fake.requests("PATCH /v1.0/me/events/")[0].body).unwrap();
    assert_eq!(
        patched,
        json!({ "subject": "Team sync (moved)", "location": { "displayName": "Room B" } })
    );

    for refused in [
        json!({ "eventId": id, "start": "2026-12-30T16:00:00" }),
        json!({ "eventId": id, "attendees": ["alex@example.com"] }),
    ] {
        let update = call(session.as_ref(), outlook::UPDATE_EVENT, refused).await;
        assert_eq!(update.outcome, ToolOutcome::Failed, "{update:?}");
    }
    assert_eq!(fake.requests("PATCH /v1.0/me/events/").len(), 1);

    let unknown = call(
        session.as_ref(),
        outlook::UPDATE_EVENT,
        json!({ "eventId": "e0000000000000000", "subject": "Nope" }),
    )
    .await;
    assert_eq!(unknown.outcome, ToolOutcome::Failed);
    let empty_update = call(
        session.as_ref(),
        outlook::UPDATE_EVENT,
        json!({ "eventId": id }),
    )
    .await;
    assert_eq!(empty_update.outcome, ToolOutcome::Failed);
    session.stop().await;
}

#[tokio::test]
async fn mailbox_and_calendar_link_independently_on_one_connector() {
    let fake = Fake::start().await;
    let vault = Arc::new(MemoryVault::default());
    let connector = fake.connector(&vault, Arc::new(FollowingBrowser::default()));
    connector.authorize(&mailbox(), Lang::Fr).await.unwrap();
    connector.authorize(&calendar(), Lang::Fr).await.unwrap();

    let mail = connector.connect(&mailbox()).await.unwrap();
    let cal = connector.connect(&calendar()).await.unwrap();
    assert_eq!(mail.tools().len(), outlook::OFFERED.len());
    assert_eq!(cal.tools().len(), outlook::CALENDAR_OFFERED.len());
    mail.stop().await;
    cal.stop().await;

    // A build without the Microsoft client refuses Outlook Calendar too.
    let no_client = HttpConnector::new(Arc::new(MemoryVault::default()), Arc::new(IdleBrowser));
    let url = ConnectionUrl::parse(outlook::CALENDAR_URL).unwrap();
    assert!(!no_client.can_sign_in(&url));
}
