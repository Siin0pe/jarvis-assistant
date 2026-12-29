//! Outlook against a fake Microsoft on one loopback port: its authorization
//! and token endpoints and Graph, one request per connection (ADR-0189).

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use jarvis_plugins::{Browser, HttpConnector, MicrosoftClient};
use jarvis_protocol::connection::outlook;
use jarvis_protocol::{
    AccountAddress, ClientRegistration, ConnectError, Connection, ConnectionFailure, ConnectionId,
    ConnectionSecret, ConnectionText, ConnectionUrl, ConnectionVault, Lang, McpConnector,
    McpSession, ToolCall, ToolCallId, ToolContent, ToolOutcome, ToolResult, TurnId,
};
use parking_lot::Mutex;
use reqwest::Url;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

use super::{FollowingBrowser, IdleBrowser, MemoryVault};

/// What the fake saw of one request.
#[derive(Debug, Clone)]
pub(super) struct Seen {
    pub(super) line: String,
    pub(super) head: String,
    pub(super) body: String,
}

/// What the fake does wrong.
#[derive(Debug, Default, PartialEq, Eq)]
enum Fault {
    #[default]
    None,
    RefusesRefresh,
    /// The next Graph request is answered 401.
    RefusesOneToken,
    /// The redirect carries another state.
    ForgesState,
    /// A refresh waits for a permit of `gate`.
    HoldsRefresh,
    /// A sending is answered this error.
    FailsSending(&'static str),
    /// A sending waits for a permit of `gate`.
    HoldsSending,
    /// A sending closes the connection without answering.
    DropsSending,
}

#[derive(Default)]
struct State {
    seen: Vec<Seen>,
    /// The number of the last tokens given.
    given: u32,
    fault: Fault,
}

pub(super) struct Fake {
    base: String,
    state: Arc<Mutex<State>>,
    gate: Arc<Semaphore>,
    /// One permit for each held refresh that arrived.
    arrived: Arc<Semaphore>,
}

impl Fake {
    pub(super) async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let fake = Self {
            base,
            state: Arc::default(),
            gate: Arc::new(Semaphore::new(0)),
            arrived: Arc::new(Semaphore::new(0)),
        };
        let (state, gate, arrived) = (
            Arc::clone(&fake.state),
            Arc::clone(&fake.gate),
            Arc::clone(&fake.arrived),
        );
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(
                    stream,
                    Arc::clone(&state),
                    Arc::clone(&gate),
                    Arc::clone(&arrived),
                ));
            }
        });
        fake
    }

    fn client(&self) -> MicrosoftClient {
        let url = |path: &str| Url::parse(&format!("{}{path}", self.base)).unwrap();
        MicrosoftClient {
            id: Some("app-1".to_owned()),
            authorize: url("/authorize"),
            token: url("/token"),
            graph: url("/v1.0/"),
        }
    }

    pub(super) fn connector(
        &self,
        vault: &Arc<MemoryVault>,
        browser: Arc<dyn Browser>,
    ) -> HttpConnector {
        HttpConnector::new(Arc::clone(vault) as Arc<dyn ConnectionVault>, browser)
            .with_microsoft(Some(self.client()))
    }

    pub(super) fn requests(&self, start: &str) -> Vec<Seen> {
        self.state
            .lock()
            .seen
            .iter()
            .filter(|seen| seen.line.starts_with(start))
            .cloned()
            .collect()
    }
}

async fn serve(
    mut stream: TcpStream,
    state: Arc<Mutex<State>>,
    gate: Arc<Semaphore>,
    arrived: Arc<Semaphore>,
) {
    let Some(seen) = read(&mut stream).await else {
        return;
    };
    state.lock().seen.push(seen.clone());
    let target = seen.line.split(' ').nth(1).unwrap_or_default().to_owned();
    let url = Url::parse(&format!("http://fake{target}")).unwrap();
    let sending = url.path() == "/v1.0/me/sendMail";
    if sending && state.lock().fault == Fault::DropsSending {
        return;
    }
    let held = {
        let guard = state.lock();
        (seen.body.contains("grant_type=refresh_token") && guard.fault == Fault::HoldsRefresh)
            || (sending && guard.fault == Fault::HoldsSending)
    };
    if held {
        arrived.add_permits(1);
        gate.acquire().await.unwrap().forget();
    }
    let (status, headers, body) = answer(&url, &seen, &mut state.lock());
    let response = format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    // A caller that stopped waiting is no failure of the fake.
    let _gone = stream.write_all(response.as_bytes()).await;
}

async fn read(stream: &mut TcpStream) -> Option<Seen> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 1024];
    loop {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&bytes);
        let Some((head, body)) = text.split_once("\r\n\r\n") else {
            continue;
        };
        let head = head.to_ascii_lowercase();
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .and_then(|length| length.parse::<usize>().ok())
            .unwrap_or(0);
        if body.len() >= length {
            return Some(Seen {
                line: text.lines().next()?.to_owned(),
                head,
                body: body.to_owned(),
            });
        }
    }
}

fn answer(url: &Url, seen: &Seen, state: &mut State) -> (&'static str, String, String) {
    let ok = |body: Value| ("200 OK", String::new(), body.to_string());
    let asked = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    match url.path() {
        "/authorize" => {
            let mut back = Url::parse(&asked("redirect_uri").unwrap()).unwrap();
            let echoed = if state.fault == Fault::ForgesState {
                "forged".to_owned()
            } else {
                asked("state").unwrap()
            };
            back.query_pairs_mut()
                .append_pair("code", "code-1")
                .append_pair("state", &echoed);
            ("302 Found", format!("Location: {back}\r\n"), String::new())
        }
        "/token" => {
            if state.fault == Fault::RefusesRefresh
                && seen.body.contains("grant_type=refresh_token")
            {
                let error = json!({ "error": "invalid_grant" }).to_string();
                return ("400 Bad Request", String::new(), error);
            }
            state.given += 1;
            ok(json!({
                "token_type": "Bearer",
                "access_token": format!("access-{}", state.given),
                "refresh_token": format!("refresh-{}", state.given),
                "expires_in": 3600,
            }))
        }
        _ if state.fault == Fault::RefusesOneToken => {
            state.fault = Fault::None;
            ("401 Unauthorized", String::new(), String::new())
        }
        "/v1.0/me/sendMail" => match state.fault {
            Fault::FailsSending(status) => (status, String::new(), String::new()),
            _ => ("202 Accepted", String::new(), String::new()),
        },
        "/v1.0/me" => ok(json!({ "userPrincipalName": "me@example.com" })),
        // Its body is lost: the status alone says the draft is saved.
        "/v1.0/me/messages" if seen.line.starts_with("POST") => {
            ("201 Created", String::new(), String::new())
        }
        "/v1.0/me/messages" | "/v1.0/me/mailFolders/inbox/messages" => ok(json!({
            "value": [{
                "id": "AAk=/../_1",
                "subject": "Invoice",
                "from": { "emailAddress": { "name": "Alex", "address": "alex@example.com" } },
                "receivedDateTime": "2026-12-01T10:00:00Z",
                "bodyPreview": "Here it is",
                "isRead": false,
            }],
        })),
        "/v1.0/me/calendarView" => ok(json!({
            "value": [{
                "id": "AAMk=/../_ev1",
                "subject": "Team sync",
                "start": { "dateTime": "2026-12-30T09:00:00", "timeZone": "UTC" },
                "end": { "dateTime": "2026-12-30T10:00:00", "timeZone": "UTC" },
                "isAllDay": false,
                "location": { "displayName": "Room A" },
                "organizer": { "emailAddress": { "name": "Alex", "address": "alex@example.com" } },
                "attendees": [{ "emailAddress": { "name": "Sam", "address": "sam@example.com" } }],
                "isCancelled": false,
                "bodyPreview": "Agenda items",
            }],
        })),
        "/v1.0/me/events" if seen.line.starts_with("POST") => {
            let body = json!({ "id": "AAMk=/../_new1" }).to_string();
            ("201 Created", String::new(), body)
        }
        path if path.starts_with("/v1.0/me/events/") && seen.line.starts_with("PATCH") => {
            ok(json!({}))
        }
        path if path.starts_with("/v1.0/me/events/") => ok(json!({
            "subject": "Team sync",
            "start": { "dateTime": "2026-12-30T09:00:00", "timeZone": "UTC" },
            "end": { "dateTime": "2026-12-30T10:00:00", "timeZone": "UTC" },
            "location": { "displayName": "Room A" },
            "body": { "content": "Bring the quarterly notes" },
        })),
        _ => ok(json!({ "subject": "Invoice", "body": { "content": "The whole text" } })),
    }
}

pub(super) fn mailbox() -> Connection {
    Connection::Online {
        id: ConnectionId::new("outlook-1"),
        name: ConnectionText::new("Outlook").unwrap(),
        url: ConnectionUrl::parse(outlook::MAILBOX_URL).unwrap(),
        publisher: None,
    }
}

fn kept(vault: &MemoryVault) -> Vec<String> {
    vault.0.lock().values().cloned().collect()
}

async fn signed_in(fake: &Fake) -> Arc<MemoryVault> {
    let vault = Arc::new(MemoryVault::default());
    fake.connector(&vault, Arc::new(FollowingBrowser::default()))
        .authorize(&mailbox(), Lang::Fr)
        .await
        .unwrap();
    vault
}

pub(super) async fn call(session: &dyn McpSession, tool: &str, arguments: Value) -> ToolResult {
    call_with(session, tool, arguments, CancellationToken::new()).await
}

async fn call_with(
    session: &dyn McpSession,
    tool: &str,
    arguments: Value,
    cancel: CancellationToken,
) -> ToolResult {
    let call = ToolCall {
        id: ToolCallId::new("call-1"),
        plugin_id: mailbox().id().owner(),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    };
    session
        .call(&TurnId::new("turn-1"), Lang::Fr, &call, cancel)
        .await
}

pub(super) fn text(result: &ToolResult) -> &str {
    match result.content.as_slice() {
        [ToolContent::Text { text }] => text,
        other => panic!("not one text: {other:?}"),
    }
}

#[tokio::test]
async fn signs_in_with_pkce_and_keeps_the_refresh_token_alone() {
    let fake = Fake::start().await;
    let vault = Arc::new(MemoryVault::default());
    let browser = Arc::new(FollowingBrowser::default());
    let connector = fake.connector(&vault, Arc::clone(&browser) as Arc<dyn Browser>);
    assert_eq!(
        connector.connect(&mailbox()).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );

    connector.authorize(&mailbox(), Lang::Fr).await.unwrap();
    let page = browser.0.lock().clone().remove(0);
    assert!(page.contains("code_challenge_method=S256"), "{page}");
    assert!(
        page.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"),
        "{page}"
    );
    assert!(page.contains("Mail.ReadWrite"), "{page}");
    assert!(page.contains("Mail.Send"), "{page}");
    assert!(!page.contains("resource="), "{page}");
    let exchange = &fake.requests("POST /token")[0];
    assert!(
        exchange.body.contains("code_verifier="),
        "{}",
        exchange.body
    );
    assert!(
        exchange.body.contains("client_id=app-1"),
        "{}",
        exchange.body
    );
    assert!(
        !exchange.body.contains("client_secret"),
        "{}",
        exchange.body
    );
    let values = kept(&vault);
    assert!(
        values.iter().any(|value| value == "refresh-1"),
        "{values:?}"
    );
    assert!(!values.iter().any(|value| value.contains("access-")));
}

#[tokio::test]
async fn connects_again_without_a_sign_in_and_keeps_the_new_refresh_token() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    // As after a restart: nothing but the store.
    let connector = fake.connector(&vault, Arc::new(IdleBrowser));
    let session = connector.connect(&mailbox()).await.unwrap();
    assert_eq!(
        session.account().map(AccountAddress::as_str),
        Some("me@example.com")
    );
    let names: Vec<_> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(names, outlook::OFFERED);
    let refresh = &fake.requests("POST /token")[1];
    assert!(
        refresh.body.contains("refresh_token=refresh-1"),
        "{}",
        refresh.body
    );
    let values = kept(&vault);
    assert!(
        values.iter().any(|value| value == "refresh-2"),
        "{values:?}"
    );
    assert!(
        !values.iter().any(|value| value == "refresh-1"),
        "{values:?}"
    );
    session.stop().await;
}

#[tokio::test]
async fn finds_reads_and_drafts_mails() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    let connector = fake.connector(&vault, Arc::new(IdleBrowser));
    let session = connector.connect(&mailbox()).await.unwrap();

    let latest = call(
        session.as_ref(),
        outlook::SEARCH_MESSAGES,
        json!({ "count": 3 }),
    )
    .await;
    assert_eq!(latest.outcome, ToolOutcome::Done, "{latest:?}");
    assert!(
        text(&latest).contains("Alex <alex@example.com>"),
        "{latest:?}"
    );
    let inbox = &fake.requests("GET /v1.0/me/mailFolders/inbox/messages?")[0];
    assert!(inbox.line.contains("%24top=3"), "{}", inbox.line);
    assert!(inbox.head.contains("authorization: bearer access-2"));

    let found = call(
        session.as_ref(),
        outlook::SEARCH_MESSAGES,
        json!({ "query": "from:alex" }),
    )
    .await;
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

    let read = call(
        session.as_ref(),
        outlook::GET_MESSAGE,
        json!({ "messageId": id }),
    )
    .await;
    assert!(text(&read).contains("The whole text"), "{read:?}");
    let one = &fake.requests("GET /v1.0/me/messages/")[0];
    assert!(
        one.line.contains("/messages/AAk=%2F..%2F_1?"),
        "{}",
        one.line
    );
    assert!(one.head.contains("outlook.body-content-type=\"text\""));

    let draft = call(
        session.as_ref(),
        outlook::CREATE_DRAFT,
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
    session.stop().await;
}

#[tokio::test]
async fn sends_a_mail_and_never_says_a_possible_one_was_not_sent() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    let connector = fake.connector(&vault, Arc::new(IdleBrowser));
    let session = connector.connect(&mailbox()).await.unwrap();
    let mail = json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" });
    let deliver = || call(session.as_ref(), outlook::SEND_MESSAGE, mail.clone());

    let sent = deliver().await;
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

    fake.state.lock().fault = Fault::FailsSending("403 Forbidden");
    let refused = deliver().await;
    assert_eq!(refused.outcome, ToolOutcome::Failed);
    assert!(text(&refused).contains("was not sent"), "{refused:?}");

    fake.state.lock().fault = Fault::FailsSending("503 Service Unavailable");
    let unconfirmed = deliver().await;
    assert_eq!(unconfirmed.outcome, ToolOutcome::Failed);
    assert!(
        text(&unconfirmed).contains("may have been sent"),
        "{unconfirmed:?}"
    );

    fake.state.lock().fault = Fault::DropsSending;
    let unanswered = deliver().await;
    assert_eq!(unanswered.outcome, ToolOutcome::Failed);
    assert!(
        text(&unanswered).contains("may have been sent"),
        "{unanswered:?}"
    );

    let before = fake.requests("POST /v1.0/me/sendMail ").len();
    let nobody = call(
        session.as_ref(),
        outlook::SEND_MESSAGE,
        json!({ "subject": "Hello", "body": "Hi" }),
    )
    .await;
    assert_eq!(nobody.outcome, ToolOutcome::Failed, "{nobody:?}");
    assert_eq!(fake.requests("POST /v1.0/me/sendMail ").len(), before);
    session.stop().await;
}

#[tokio::test]
async fn a_sending_cut_short_says_it_may_have_been_sent() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    let connector = fake.connector(&vault, Arc::new(IdleBrowser));
    let session: Arc<dyn McpSession> = Arc::from(connector.connect(&mailbox()).await.unwrap());
    let mail = json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" });

    // Cancelled before starting: nothing was sent.
    let already = CancellationToken::new();
    already.cancel();
    let not_started = call_with(
        session.as_ref(),
        outlook::SEND_MESSAGE,
        mail.clone(),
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
    fake.state.lock().fault = Fault::HoldsSending;
    let token = CancellationToken::new();
    let in_flight = tokio::spawn({
        let session = Arc::clone(&session);
        let mail = mail.clone();
        let token = token.clone();
        async move { call_with(session.as_ref(), outlook::SEND_MESSAGE, mail, token).await }
    });
    fake.arrived.acquire().await.unwrap().forget();
    token.cancel();
    let cancelled = in_flight.await.unwrap();
    assert_eq!(cancelled.outcome, ToolOutcome::Failed);
    assert!(
        text(&cancelled).contains("may have been sent"),
        "{cancelled:?}"
    );

    // Disconnected in flight: the mail may already have left too.
    let stopping = tokio::spawn({
        let session = Arc::clone(&session);
        async move { call(session.as_ref(), outlook::SEND_MESSAGE, mail).await }
    });
    fake.arrived.acquire().await.unwrap().forget();
    session.stop().await;
    let disconnected = stopping.await.unwrap();
    fake.gate.add_permits(2);
    assert_eq!(disconnected.outcome, ToolOutcome::Failed);
    assert!(
        text(&disconnected).contains("may have been sent"),
        "{disconnected:?}"
    );

    // Already disconnected: nothing was sent.
    let before = fake.requests("POST /v1.0/me/sendMail ").len();
    let after_stop = call(
        session.as_ref(),
        outlook::SEND_MESSAGE,
        json!({ "to": ["alex@example.com"], "subject": "Hello", "body": "Hi" }),
    )
    .await;
    assert_eq!(after_stop.outcome, ToolOutcome::Failed);
    assert!(
        !text(&after_stop).contains("may have been sent"),
        "{after_stop:?}"
    );
    assert_eq!(fake.requests("POST /v1.0/me/sendMail ").len(), before);
}

#[tokio::test]
async fn a_sign_in_from_before_sending_signs_in_once_more() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    // The header an earlier version wrote, without the right to send.
    vault.0.lock().insert(
        (mailbox().id().clone(), ConnectionSecret::OAuth),
        r#"{"generation":0,"parts":1}"#.to_owned(),
    );
    let connector = fake.connector(&vault, Arc::new(FollowingBrowser::default()));
    assert_eq!(
        connector.connect(&mailbox()).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );
    assert_eq!(
        fake.requests("POST /token").len(),
        1,
        "no refresh was tried"
    );

    connector.authorize(&mailbox(), Lang::Fr).await.unwrap();
    for _ in 0..2 {
        let connector = fake.connector(&vault, Arc::new(IdleBrowser));
        connector.connect(&mailbox()).await.unwrap().stop().await;
    }
}

#[tokio::test]
async fn a_token_graph_refuses_is_renewed_once() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    let connector = fake.connector(&vault, Arc::new(IdleBrowser));
    let session = connector.connect(&mailbox()).await.unwrap();
    fake.state.lock().fault = Fault::RefusesOneToken;
    let latest = call(session.as_ref(), outlook::SEARCH_MESSAGES, json!({})).await;
    assert_eq!(latest.outcome, ToolOutcome::Done, "{latest:?}");
    let asked = fake.requests("GET /v1.0/me/mailFolders/inbox/messages?");
    assert_eq!(asked.len(), 2);
    assert!(asked[1].head.contains("authorization: bearer access-3"));
    session.stop().await;
}

#[tokio::test]
async fn a_refused_refresh_asks_for_a_sign_in() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    fake.state.lock().fault = Fault::RefusesRefresh;
    let connector = fake.connector(&vault, Arc::new(IdleBrowser));
    assert_eq!(
        connector.connect(&mailbox()).await.err(),
        Some(ConnectError::AuthorizationRequired)
    );
}

#[tokio::test]
async fn a_redirect_with_another_state_keeps_nothing() {
    let fake = Fake::start().await;
    fake.state.lock().fault = Fault::ForgesState;
    let vault = Arc::new(MemoryVault::default());
    let refused = fake
        .connector(&vault, Arc::new(FollowingBrowser::default()))
        .authorize(&mailbox(), Lang::Fr)
        .await;
    assert!(
        matches!(
            refused,
            Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                ..
            })
        ),
        "{refused:?}"
    );
    assert!(fake.requests("POST /token").is_empty());
    assert_eq!(kept(&vault), Vec::<String>::new());
}

#[tokio::test]
async fn a_sign_out_during_a_refresh_leaves_nothing_kept() {
    let fake = Fake::start().await;
    let vault = signed_in(&fake).await;
    fake.state.lock().fault = Fault::HoldsRefresh;
    let connector = Arc::new(fake.connector(&vault, Arc::new(IdleBrowser)));
    let connecting = {
        let connector = Arc::clone(&connector);
        tokio::spawn(async move { connector.connect(&mailbox()).await.map(drop) })
    };
    fake.arrived.acquire().await.unwrap().forget();
    let forgetting = {
        let connector = Arc::clone(&connector);
        tokio::spawn(async move { connector.forget(&mailbox()).await })
    };
    // Time for a sign-out that would not wait for the refresh to run.
    tokio::time::sleep(Duration::from_millis(200)).await;
    fake.gate.add_permits(1);
    forgetting.await.unwrap().unwrap();
    // The connection under way may end either way; the store may not.
    let _connected = connecting.await.unwrap();
    assert_eq!(kept(&vault), Vec::<String>::new());
    assert!(
        !vault
            .0
            .lock()
            .contains_key(&(mailbox().id().clone(), ConnectionSecret::OAuth))
    );
}

#[tokio::test]
async fn a_build_without_the_client_does_not_offer_outlook() {
    let vault = Arc::new(MemoryVault::default());
    let connector = HttpConnector::new(vault, Arc::new(IdleBrowser));
    let url = ConnectionUrl::parse(outlook::MAILBOX_URL).unwrap();
    assert!(!connector.can_sign_in(&url));
    assert!(matches!(
        connector.connect(&mailbox()).await,
        Err(ConnectError::Failed {
            failure: ConnectionFailure::ClientMissing,
            ..
        })
    ));
    connector.forget(&mailbox()).await.unwrap();
}

#[tokio::test]
async fn how_outlook_signs_in_is_known_without_asking() {
    let fake = Fake::start().await;
    let connector = fake.connector(&Arc::default(), Arc::new(IdleBrowser));
    for (address, expected_scope) in [
        (outlook::MAILBOX_URL, "Mail.ReadWrite"),
        (outlook::CALENDAR_URL, "Calendars.ReadWrite"),
    ] {
        let url = ConnectionUrl::parse(address).unwrap();
        assert!(connector.can_sign_in(&url), "{address}");
        let metadata = connector.inspect(&url).await.unwrap();
        let auth = metadata.authorization.expect("authorization metadata");
        assert_eq!(auth.registration, ClientRegistration::Registered);
        assert!(
            auth.scopes.iter().any(|scope| scope == expected_scope),
            "{:?}",
            auth.scopes
        );
    }
    assert!(fake.state.lock().seen.is_empty());
}
