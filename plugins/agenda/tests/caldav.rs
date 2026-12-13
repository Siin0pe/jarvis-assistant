//! The agenda server against a `CalDAV` server of the test, on the loopback
//! with made-up credentials: the planning read with a `REPORT`, an event
//! with attendees written with a `PUT` that holds them, the password only
//! in the `Authorization` header.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/agenda.rs"]
mod support;

use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::json;
use support::{Agenda, in_minutes};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// The credentials of the fake server; no account anywhere.
const USER: &str = "test-user";
const PASSWORD: &str = "test-password-not-real";
/// `test-user:test-password-not-real` in base 64.
const BASIC: &str = "Basic dGVzdC11c2VyOnRlc3QtcGFzc3dvcmQtbm90LXJlYWw=";

/// One request the fake server got.
#[derive(Debug, Clone)]
struct Seen {
    method: String,
    path: String,
    authorization: Option<String>,
    if_none_match: Option<String>,
    body: String,
}

/// The calendar the fake server answers a `REPORT` with.
const STORED: &str = "BEGIN:VCALENDAR&#13;\nVERSION:2.0&#13;\nPRODID:-//Test//EN&#13;\nBEGIN:VEVENT&#13;\nUID:standup@test&#13;\nDTSTAMP:20261201T000000Z&#13;\nDTSTART:20270201T090000Z&#13;\nDTEND:20270201T091500Z&#13;\nSUMMARY:Stand-up &amp; café&#13;\nEND:VEVENT&#13;\nEND:VCALENDAR&#13;\n";

/// `text` as XML character data.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('\r', "&#13;")
}

/// Starts a `CalDAV` server on the loopback that records each request;
/// gives its calendar's address.
async fn fake_caldav(seen: Arc<Mutex<Vec<Seen>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let seen = Arc::clone(&seen);
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut read = BufReader::new(read);
                let mut line = String::new();
                read.read_line(&mut line).await.expect("a request line");
                let mut parts = line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_owned();
                let path = parts.next().unwrap_or_default().to_owned();
                let (mut length, mut authorization, mut if_none_match) = (0, None, None);
                loop {
                    let mut header = String::new();
                    read.read_line(&mut header).await.expect("a header");
                    let header = header.trim_end();
                    if header.is_empty() {
                        break;
                    }
                    let (name, value) = header.split_once(':').expect("a header");
                    let value = value.trim().to_owned();
                    match name.to_ascii_lowercase().as_str() {
                        "content-length" => length = value.parse().expect("a length"),
                        "authorization" => authorization = Some(value),
                        "if-none-match" => if_none_match = Some(value),
                        _ => {}
                    }
                }
                let mut body = vec![0; length];
                read.read_exact(&mut body).await.expect("the body");
                let body = String::from_utf8(body).expect("UTF-8");
                let allowed = authorization.as_deref() == Some(BASIC);
                let answer = match (allowed, method.as_str()) {
                    (false, _) => "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
                    (true, "REPORT") => {
                        // The calendar, and every event written to it.
                        let written: Vec<String> = seen
                            .lock()
                            .iter()
                            .filter(|request| request.method == "PUT")
                            .map(|request| escaped(&request.body))
                            .collect();
                        let responses: Vec<String> = std::iter::once(STORED.to_owned())
                            .chain(written)
                            .map(|calendar| format!("<d:response><d:href>/cal/x.ics</d:href><d:propstat><d:prop><c:calendar-data>{calendar}</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"))
                            .collect();
                        let responses = responses.concat();
                        let xml = format!(
                            "<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\">{responses}</d:multistatus>"
                        );
                        format!(
                            "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{xml}",
                            xml.len()
                        )
                    }
                    (true, "PUT") => "HTTP/1.1 201 Created\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
                    (true, _) => "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned(),
                };
                seen.lock().push(Seen {
                    method,
                    path,
                    authorization,
                    if_none_match,
                    body,
                });
                write
                    .write_all(answer.as_bytes())
                    .await
                    .expect("the answer");
                write.shutdown().await.expect("the end");
            });
        }
    });
    format!("http://{address}/cal/")
}

#[tokio::test]
async fn the_caldav_planning_is_read_and_an_invitation_written_to_the_server() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let url = fake_caldav(Arc::clone(&seen)).await;
    let data = tempfile::tempdir().expect("a data folder");
    let mut agenda = Agenda::start(
        data.path(),
        &[
            ("JARVIS_SETTING_CALDAV_URL", url.as_str()),
            ("JARVIS_SETTING_CALDAV_USERNAME", USER),
            ("JARVIS_SETTING_CALDAV_PASSWORD", PASSWORD),
            ("JARVIS_SETTING_EMAIL", "moi@example.org"),
            ("JARVIS_SETTING_REMINDER_MINUTES", "0"),
        ],
    )
    .await;

    let (listed, ok) = agenda
        .call(
            "agenda.list",
            json!({ "from": "2027-02-01T00:00", "to": "2027-02-02T00:00", "timeZone": "UTC" }),
        )
        .await;
    assert!(ok, "{listed}");
    assert!(
        listed.contains("2027-02-01 09:00–09:15 Stand-up & café (caldav)"),
        "{listed}"
    );

    let (created, ok) = agenda
        .call(
            "agenda.create",
            json!({
                "title": "Point projet",
                "start": in_minutes(5),
                "minutes": 45,
                "timeZone": "UTC",
                "attendees": ["paul@example.org"]
            }),
        )
        .await;
    assert!(ok, "{created}");
    assert!(created.contains("paul@example.org"), "{created}");
    let (listed, ok) = agenda
        .call(
            "agenda.list",
            json!({ "from": in_minutes(0), "to": in_minutes(60), "timeZone": "UTC" }),
        )
        .await;
    assert!(ok && listed.contains("Point projet (caldav)"), "{listed}");
    // Starting in 5 minutes, but a lead of 0 says no event without an
    // alarm of its own.
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(2), agenda.notices.recv())
            .await
            .is_err()
    );

    let seen = seen.lock().clone();
    let put = seen
        .iter()
        .find(|request| request.method == "PUT")
        .expect("a PUT");
    assert!(
        put.path.starts_with("/cal/")
            && std::path::Path::new(&put.path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ics")),
        "{}",
        put.path
    );
    assert_eq!(put.if_none_match.as_deref(), Some("*"));
    let unfolded = put.body.replace("\r\n ", "");
    assert!(unfolded.contains("SUMMARY:Point projet"), "{unfolded}");
    assert!(
        unfolded.contains("ORGANIZER:mailto:moi@example.org"),
        "{unfolded}"
    );
    assert!(unfolded.contains("mailto:paul@example.org"), "{unfolded}");
    for request in &seen {
        assert_eq!(request.authorization.as_deref(), Some(BASIC));
        assert!(!request.path.contains(PASSWORD) && !request.body.contains(PASSWORD));
    }
    let report = seen
        .iter()
        .find(|request| request.method == "REPORT")
        .expect("a REPORT");
    assert!(report.body.contains("time-range"), "{}", report.body);
}

#[tokio::test]
async fn a_refused_password_is_told_without_the_password() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let url = fake_caldav(Arc::clone(&seen)).await;
    let data = tempfile::tempdir().expect("a data folder");
    let agenda = Agenda::start(
        data.path(),
        &[
            ("JARVIS_SETTING_CALDAV_URL", url.as_str()),
            ("JARVIS_SETTING_CALDAV_USERNAME", USER),
            ("JARVIS_SETTING_CALDAV_PASSWORD", "wrong-made-up"),
        ],
    )
    .await;
    let (listed, ok) = agenda
        .call(
            "agenda.list",
            json!({ "from": "2027-02-01T00:00", "to": "2027-02-02T00:00", "timeZone": "UTC" }),
        )
        .await;
    assert!(ok, "{listed}");
    assert!(listed.contains("Not read:"), "{listed}");
    assert!(listed.contains("password"), "{listed}");
    assert!(!listed.contains("wrong-made-up"), "{listed}");
}
