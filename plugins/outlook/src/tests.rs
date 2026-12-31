//! The plugin's tools against a fake Microsoft Graph on one loopback port
//! (ADR-0189): the mailbox and the calendar, their account tokens, the names
//! of their objects, a sending cut short.

use std::collections::BTreeMap;

use jarvis_protocol::{MCP_META_ACCOUNTS, MCP_META_NAMES, ToolOutcome};
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, MetaObject};
use serde_json::{Map, Value, json};
use tokio_util::sync::CancellationToken;

use crate::calendar::Done;
use crate::names::{
    CREATE_DRAFT, CREATE_EVENT, GET_EVENT, GET_MESSAGE, LIST_EVENTS, OutlookTool, SEARCH_MESSAGES,
    SEND_MESSAGE, UPDATE_EVENT,
};
use crate::server::OutlookServer;
use crate::test_server::{Fake, Fault};

#[derive(Debug)]
struct Answer {
    outcome: ToolOutcome,
    text: String,
    names: Option<BTreeMap<String, String>>,
}

impl Answer {
    fn from(done: Result<Done, String>) -> Self {
        match done {
            Ok(done) => Self {
                outcome: ToolOutcome::Done,
                text: done.text,
                names: done.names,
            },
            Err(reason) => Self {
                outcome: ToolOutcome::Failed,
                text: reason,
                names: None,
            },
        }
    }
}

fn text(answer: &Answer) -> &str {
    &answer.text
}

fn server(fake: &Fake) -> OutlookServer {
    OutlookServer::new(&fake.config()).unwrap()
}

async fn call_with(
    server: &OutlookServer,
    tool: &str,
    arguments: Value,
    token: Option<&str>,
    cancel: CancellationToken,
) -> Answer {
    let tool = OutlookTool::from_name(tool).unwrap();
    let done = server
        .dispatch(tool, &arguments, token.map(str::to_owned), cancel)
        .await;
    Answer::from(done)
}

async fn call(server: &OutlookServer, tool: &str, arguments: Value) -> Answer {
    call_with(
        server,
        tool,
        arguments,
        Some("access-1"),
        CancellationToken::new(),
    )
    .await
}

#[test]
fn the_tools_served_are_every_name_in_order() {
    let served: Vec<String> = OutlookServer::all_tools()
        .into_iter()
        .map(|tool| tool.name.into_owned())
        .collect();
    let named: Vec<String> = OutlookTool::ALL
        .iter()
        .map(|tool| tool.name().to_owned())
        .collect();
    assert_eq!(served, named);
}

fn call_request(name: &'static str, arguments: Value) -> CallToolRequestParams {
    let mut request = CallToolRequestParams::new(name);
    if let Value::Object(map) = arguments {
        request.arguments = Some(map);
    }
    request
}

fn complete(response: CallToolResponse) -> CallToolResult {
    match response {
        CallToolResponse::Complete(result) => result,
        other => panic!("not a completed tool result: {other:?}"),
    }
}

#[tokio::test]
async fn call_tool_routes_by_name_reads_meta_tokens_and_returns_names() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let empty_meta = MetaObject(Map::new());

    let unknown = server
        .handle_call(
            call_request("outlook_delete_message", json!({})),
            &empty_meta,
            CancellationToken::new(),
        )
        .await
        .expect_err("an unknown tool is refused");
    assert!(
        unknown
            .message
            .contains("unknown tool outlook_delete_message"),
        "{unknown:?}"
    );

    let mut meta = Map::new();
    meta.insert(
        MCP_META_ACCOUNTS.to_owned(),
        json!({ "outlook_calendar": "calendar-meta-token" }),
    );
    let meta = MetaObject(meta);
    let response = server
        .handle_call(
            call_request(LIST_EVENTS, json!({})),
            &meta,
            CancellationToken::new(),
        )
        .await
        .expect("a known tool answers");
    let result = complete(response);
    assert_eq!(result.is_error, Some(false), "{result:?}");
    let names = result
        .meta
        .as_ref()
        .and_then(|meta| meta.0.get(MCP_META_NAMES))
        .and_then(Value::as_object)
        .expect("the event names in _meta");
    assert!(
        names
            .values()
            .filter_map(Value::as_str)
            .any(|name| name.starts_with("Team sync (")),
        "{names:?}"
    );
    let view = &fake.requests("GET /v1.0/me/calendarView?")[0];
    assert!(
        view.head
            .contains("authorization: bearer calendar-meta-token")
    );

    // Mailbox token absent from `_meta`: error result without hitting Graph.
    let unlinked = complete(
        server
            .handle_call(
                call_request(SEARCH_MESSAGES, json!({})),
                &meta,
                CancellationToken::new(),
            )
            .await
            .expect("an unlinked account is a tool error"),
    );
    assert_eq!(unlinked.is_error, Some(true), "{unlinked:?}");
    let inbox = fake.requests("GET /v1.0/me/mailFolders/inbox/messages?");
    assert!(inbox.is_empty());

    // Pre-cancelled call: error result without hitting Graph.
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let stopped = complete(
        server
            .handle_call(
                call_request(
                    SEND_MESSAGE,
                    json!({ "to": ["alex@example.com"], "subject": "Hi", "body": "Hello" }),
                ),
                &empty_meta,
                cancelled,
            )
            .await
            .expect("a cancelled call is a tool error"),
    );
    assert_eq!(stopped.is_error, Some(true), "{stopped:?}");
    assert!(fake.requests("POST /v1.0/me/sendMail ").is_empty());
}

#[tokio::test]
async fn finds_reads_and_drafts_mails() {
    let fake = Fake::start().await;
    let server = server(&fake);

    let latest = call(&server, SEARCH_MESSAGES, json!({ "count": 3 })).await;
    assert_eq!(latest.outcome, ToolOutcome::Done, "{latest:?}");
    assert!(
        text(&latest).contains("Alex <alex@example.com>"),
        "{latest:?}"
    );
    let inbox = &fake.requests("GET /v1.0/me/mailFolders/inbox/messages?")[0];
    assert!(inbox.line.contains("%24top=3"), "{}", inbox.line);
    assert!(inbox.head.contains("authorization: bearer access-1"));

    let found = call(&server, SEARCH_MESSAGES, json!({ "query": "from:alex" })).await;
    assert_eq!(found.outcome, ToolOutcome::Done, "{found:?}");
    let search = &fake.requests("GET /v1.0/me/messages?")[0];
    assert!(
        search.line.contains("%24search=%22from%3Aalex%22"),
        "{}",
        search.line
    );
    assert!(!search.line.contains("orderby"), "{}", search.line);

    // The id given is one a later turn keeps: letters and digits (ADR-0180).
    let listed: Value = serde_json::from_str(text(&found)).unwrap();
    let id = listed["emails"][0]["id"].as_str().unwrap();
    assert!(id.bytes().all(|byte| byte.is_ascii_alphanumeric()), "{id}");

    let read = call(&server, GET_MESSAGE, json!({ "messageId": id })).await;
    assert!(text(&read).contains("The whole text"), "{read:?}");
    let one = &fake.requests("GET /v1.0/me/messages/")[0];
    assert!(
        one.line.contains("/messages/AAk=%2F..%2F_1?"),
        "{}",
        one.line
    );
    assert!(one.head.contains("outlook.body-content-type=\"text\""));

    let draft = call(
        &server,
        CREATE_DRAFT,
        json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" }),
    )
    .await;
    assert_eq!(draft.outcome, ToolOutcome::Done, "{draft:?}");
    assert!(text(&draft).contains("not sent"), "{draft:?}");
    let posted: Value =
        serde_json::from_str(&fake.requests("POST /v1.0/me/messages ")[0].body).unwrap();
    assert_eq!(posted["subject"], "Hello");
    assert_eq!(
        posted["body"],
        json!({ "contentType": "Text", "content": "Hi" })
    );
    assert_eq!(
        posted["toRecipients"],
        json!([{ "emailAddress": { "address": "alex@example.com" } }])
    );
}

#[tokio::test]
async fn sends_a_mail_and_never_says_a_possible_one_was_not_sent() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let mail = json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" });

    let sent = call(&server, SEND_MESSAGE, mail.clone()).await;
    assert_eq!(sent.outcome, ToolOutcome::Done, "{sent:?}");
    let posted: Value =
        serde_json::from_str(&fake.requests("POST /v1.0/me/sendMail ")[0].body).unwrap();
    assert_eq!(posted["message"]["subject"], "Hello");
    assert_eq!(
        posted["message"]["toRecipients"],
        json!([{ "emailAddress": { "address": "alex@example.com" } }])
    );
    assert!(posted["message"].get("ccRecipients").is_none());
    assert!(posted["message"].get("bccRecipients").is_none());

    fake.set_fault(Fault::FailsSending("403 Forbidden"));
    let refused = call(&server, SEND_MESSAGE, mail.clone()).await;
    assert_eq!(refused.outcome, ToolOutcome::Failed);
    assert!(text(&refused).contains("was not sent"), "{refused:?}");

    fake.set_fault(Fault::FailsSending("503 Service Unavailable"));
    let unconfirmed = call(&server, SEND_MESSAGE, mail.clone()).await;
    assert_eq!(unconfirmed.outcome, ToolOutcome::Failed);
    assert!(
        text(&unconfirmed).contains("may have been sent"),
        "{unconfirmed:?}"
    );

    fake.set_fault(Fault::DropsSending);
    let unanswered = call(&server, SEND_MESSAGE, mail).await;
    assert_eq!(unanswered.outcome, ToolOutcome::Failed);
    assert!(
        text(&unanswered).contains("may have been sent"),
        "{unanswered:?}"
    );

    let before = fake.requests("POST /v1.0/me/sendMail ").len();
    let nobody = call(
        &server,
        SEND_MESSAGE,
        json!({ "subject": "Hello", "body": "Hi" }),
    )
    .await;
    assert_eq!(nobody.outcome, ToolOutcome::Failed, "{nobody:?}");
    assert_eq!(fake.requests("POST /v1.0/me/sendMail ").len(), before);
}

#[tokio::test]
async fn a_sending_cut_short_says_it_may_have_been_sent() {
    let fake = Fake::start().await;
    let server = std::sync::Arc::new(server(&fake));
    let mail = json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" });

    // Cancelled before starting: nothing was sent.
    let already = CancellationToken::new();
    already.cancel();
    let not_started = call_with(
        &server,
        SEND_MESSAGE,
        mail.clone(),
        Some("access-1"),
        already,
    )
    .await;
    assert_eq!(not_started.outcome, ToolOutcome::Failed);
    assert!(
        !text(&not_started).contains("may have been sent"),
        "{not_started:?}"
    );
    assert!(fake.requests("POST /v1.0/me/sendMail ").is_empty());

    // Cancelled in flight: the mail may already have left.
    fake.set_fault(Fault::HoldsSending);
    let token = CancellationToken::new();
    let in_flight = tokio::spawn({
        let server = std::sync::Arc::clone(&server);
        let mail = mail.clone();
        let token = token.clone();
        async move { call_with(server.as_ref(), SEND_MESSAGE, mail, Some("access-1"), token).await }
    });
    fake.arrived().await;
    token.cancel();
    let cancelled = in_flight.await.unwrap();
    fake.release(1);
    assert_eq!(cancelled.outcome, ToolOutcome::Failed);
    assert!(
        text(&cancelled).contains("may have been sent"),
        "{cancelled:?}"
    );

    // No linked account: nothing was sent.
    let before = fake.requests("POST /v1.0/me/sendMail ").len();
    let unlinked = call_with(
        &server,
        SEND_MESSAGE,
        json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" }),
        None,
        CancellationToken::new(),
    )
    .await;
    assert_eq!(unlinked.outcome, ToolOutcome::Failed);
    assert!(
        !text(&unlinked).contains("may have been sent"),
        "{unlinked:?}"
    );
    assert_eq!(fake.requests("POST /v1.0/me/sendMail ").len(), before);
}

async fn listed_calendar(server: &OutlookServer) -> (Answer, String) {
    let listed = call(
        server,
        LIST_EVENTS,
        json!({
            "start": "2026-12-30T00:00:00+01:00",
            "end": "2026-12-31T00:00:00+01:00",
            "count": 5,
        }),
    )
    .await;
    let parsed: Value = serde_json::from_str(text(&listed)).unwrap();
    let id = parsed["events"][0]["id"].as_str().unwrap().to_owned();
    (listed, id)
}

#[tokio::test]
async fn calendar_lists_and_reads_events() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let (listed, id) = listed_calendar(&server).await;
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

    let read = call(&server, GET_EVENT, json!({ "eventId": id })).await;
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
}

#[tokio::test]
async fn calendar_creates_an_event_with_its_guests_and_names_it() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let created = call(
        &server,
        CREATE_EVENT,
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
}

#[tokio::test]
async fn calendar_changes_only_the_fields_given_of_a_listed_event() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let (_listed, id) = listed_calendar(&server).await;
    let updated = call(
        &server,
        UPDATE_EVENT,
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
        let update = call(&server, UPDATE_EVENT, refused).await;
        assert_eq!(update.outcome, ToolOutcome::Failed, "{update:?}");
    }
    assert_eq!(fake.requests("PATCH /v1.0/me/events/").len(), 1);

    let unknown = call(
        &server,
        UPDATE_EVENT,
        json!({ "eventId": "e0000000000000000", "subject": "Nope" }),
    )
    .await;
    assert_eq!(unknown.outcome, ToolOutcome::Failed);
    let empty_update = call(&server, UPDATE_EVENT, json!({ "eventId": id })).await;
    assert_eq!(empty_update.outcome, ToolOutcome::Failed);
}

#[tokio::test]
async fn mailbox_and_calendar_use_their_own_account_tokens() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let mail = call_with(
        &server,
        SEARCH_MESSAGES,
        json!({}),
        Some("mail-token"),
        CancellationToken::new(),
    )
    .await;
    assert_eq!(mail.outcome, ToolOutcome::Done, "{mail:?}");
    let inbox = &fake.requests("GET /v1.0/me/mailFolders/inbox/messages?")[0];
    assert!(inbox.head.contains("authorization: bearer mail-token"));

    let calendar = call_with(
        &server,
        LIST_EVENTS,
        json!({}),
        None,
        CancellationToken::new(),
    )
    .await;
    assert_eq!(calendar.outcome, ToolOutcome::Failed, "{calendar:?}");
    assert!(text(&calendar).contains("Outlook Calendar asks for a new sign-in"));
    assert!(fake.requests("GET /v1.0/me/calendarView?").is_empty());

    let calendar = call_with(
        &server,
        LIST_EVENTS,
        json!({}),
        Some("calendar-token"),
        CancellationToken::new(),
    )
    .await;
    assert_eq!(calendar.outcome, ToolOutcome::Done, "{calendar:?}");
    let view = &fake.requests("GET /v1.0/me/calendarView?")[0];
    assert!(view.head.contains("authorization: bearer calendar-token"));
}

#[tokio::test]
async fn the_notes_of_an_online_meeting_are_not_replaced() {
    let fake = Fake::start().await;
    let server = server(&fake);
    let (_listed, id) = listed_calendar(&server).await;
    let changed = json!({ "eventId": id, "body": "New notes" });
    let update = call(&server, UPDATE_EVENT, changed).await;
    assert_eq!(update.outcome, ToolOutcome::Done, "{update:?}");
    let patch = &fake.requests("PATCH /v1.0/me/events/")[0];
    assert!(patch.body.contains("New notes"), "{}", patch.body);
    assert!(!patch.line.contains("select"), "{}", patch.line);
    fake.set_fault(Fault::OnlineMeeting);
    let update = call(
        &server,
        UPDATE_EVENT,
        json!({ "eventId": id, "body": "New notes" }),
    )
    .await;
    assert_eq!(update.outcome, ToolOutcome::Failed, "{update:?}");
    assert_eq!(fake.requests("PATCH /v1.0/me/events/").len(), 1);
}

#[tokio::test]
async fn each_tool_takes_the_personal_or_work_token_and_refuses_both() {
    let fake = Fake::start().await;
    let server = server(&fake);
    for (tool, personal, work) in [
        (SEARCH_MESSAGES, "outlook", "outlook_work"),
        (LIST_EVENTS, "outlook_calendar", "outlook_work_calendar"),
    ] {
        for (lent, refused) in [
            (json!({ work: "work-token" }), false),
            (json!({ personal: "personal-token", work: null }), true),
        ] {
            let mut meta = Map::new();
            meta.insert(MCP_META_ACCOUNTS.to_owned(), lent);
            let result = complete(
                server
                    .handle_call(
                        call_request(tool, json!({})),
                        &MetaObject(meta),
                        CancellationToken::new(),
                    )
                    .await
                    .expect("a known tool answers"),
            );
            assert_eq!(result.is_error, Some(refused), "{tool}: {result:?}");
        }
    }
}
