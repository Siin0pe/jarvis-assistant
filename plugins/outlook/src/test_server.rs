//! Microsoft Graph on this machine, for the tests: it answers the endpoints
//! the plugin calls and keeps the requests it got.

use std::sync::Arc;

use parking_lot::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;

use serde_json::{Value, json};

use crate::graph::Url;
use crate::server::Config;

/// What the fake saw of one request.
#[derive(Debug, Clone)]
pub(crate) struct Seen {
    pub(crate) line: String,
    pub(crate) head: String,
    pub(crate) body: String,
}

/// What the fake does wrong.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) enum Fault {
    #[default]
    None,
    /// A sending is answered this error.
    FailsSending(&'static str),
    /// A sending waits for a permit of `gate`.
    HoldsSending,
    /// A sending closes the connection without answering.
    DropsSending,
    /// The event read is an online meeting.
    OnlineMeeting,
}

#[derive(Default)]
struct State {
    seen: Vec<Seen>,
    fault: Fault,
}

pub(crate) struct Fake {
    base: String,
    state: Arc<Mutex<State>>,
    gate: Arc<Semaphore>,
    /// One permit for each held sending that arrived.
    arrived: Arc<Semaphore>,
}

impl Fake {
    pub(crate) async fn start() -> Self {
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

    pub(crate) fn config(&self) -> Config {
        Config {
            graph: format!("{}/v1.0/", self.base),
            https_only: false,
        }
    }

    pub(crate) fn set_fault(&self, fault: Fault) {
        self.state.lock().fault = fault;
    }

    pub(crate) fn release(&self, permits: usize) {
        self.gate.add_permits(permits);
    }

    pub(crate) async fn arrived(&self) {
        self.arrived.acquire().await.unwrap().forget();
    }

    pub(crate) fn requests(&self, start: &str) -> Vec<Seen> {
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
    if sending && state.lock().fault == Fault::HoldsSending {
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
    match url.path() {
        "/v1.0/me/sendMail" => match state.fault {
            Fault::FailsSending(status) => (status, String::new(), String::new()),
            _ => ("202 Accepted", String::new(), String::new()),
        },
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
            "isOnlineMeeting": state.fault == Fault::OnlineMeeting,
        })),
        _ => ok(json!({ "subject": "Invoice", "body": { "content": "The whole text" } })),
    }
}
