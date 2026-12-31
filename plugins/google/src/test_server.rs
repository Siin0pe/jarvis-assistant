//! Google's MCP servers on this machine, for the tests: each account's
//! endpoint answers in JSON over Streamable HTTP, lists its service's tools,
//! answers the calls and asks Google's approval form when told to.

#![expect(
    clippy::disallowed_types,
    reason = "the fake's lock only guards its fields between awaits, never held across one"
)]

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::server::Config;
use crate::servers::SERVERS;

/// How the fake answers the calls.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Behaviour {
    /// It speaks 2026-07-28 and asks Google's approval form before every call.
    pub(crate) asks_approval: bool,
    /// Every call answers this error result.
    pub(crate) call_error: Option<&'static str>,
    /// Every call stays open without answering.
    pub(crate) hang: bool,
}

/// One request the fake received.
#[derive(Debug, Clone)]
pub(crate) struct Seen {
    pub(crate) path: String,
    pub(crate) authorization: Option<String>,
    pub(crate) message: Value,
}

#[derive(Default)]
struct State {
    seen: Vec<Seen>,
    ran: Vec<(String, Value)>,
}

/// A running fake, one endpoint per account id.
pub(crate) struct Fake {
    base: String,
    behaviour: Behaviour,
    state: Arc<Mutex<State>>,
}

impl Fake {
    /// Starts the fake on a free loopback port.
    pub(crate) async fn start(behaviour: Behaviour) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, behaviour, Arc::clone(&shared)));
            }
        });
        Self {
            base,
            behaviour,
            state,
        }
    }

    /// The endpoints of the six Google accounts, aimed at the fake.
    pub(crate) fn config(&self) -> Config {
        Config {
            endpoints: SERVERS
                .iter()
                .map(|server| {
                    (
                        server.account.to_owned(),
                        format!("{}/{}", self.base, server.account),
                    )
                })
                .collect(),
            https_only: false,
        }
    }

    /// The requests the fake received, in order.
    pub(crate) fn seen(&self) -> Vec<Seen> {
        self.state.lock().unwrap().seen.clone()
    }

    /// The calls that ran (their tool name and arguments), in order.
    pub(crate) fn ran(&self) -> Vec<(String, Value)> {
        self.state.lock().unwrap().ran.clone()
    }
}

fn tools_for(account: &str) -> Vec<Value> {
    let names: &[&str] = match account {
        "google_calendar" => &["list_events", "create_event", "delete_event"],
        "gmail" => &["send_message", "search_threads", "reply"],
        "google_drive" => &[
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
        ],
        "google_sheets" => &[
            "get_spreadsheet",
            "get_values",
            "append_values",
            "update_values",
            "update_formulas",
            "batch_clear_values",
        ],
        "google_docs" => &["read_doc", "update_doc"],
        "google_slides" => &[
            "read_presentation",
            "read_slide_page",
            "update_presentation",
        ],
        _ => &[],
    };
    names
        .iter()
        .map(|name| {
            json!({
                "name": name,
                "description": "Google's.",
                "inputSchema": { "type": "object", "properties": {} },
            })
        })
        .collect()
}

/// Whether the call carries the user's yes, with the state it was asked with.
fn approved(params: &Value) -> bool {
    params["requestState"] == "sealed-1"
        && params["inputResponses"]["approval_choice"]
            == json!({ "action": "accept", "content": { "approval_choice": "ALLOW_ONCE" } })
}

/// The approval form of Google's guide.
fn approval() -> Value {
    json!({
        "resultType": "input_required",
        "requestState": "sealed-1",
        "inputRequests": { "approval_choice": {
            "method": "elicitation/create",
            "params": {
                "mode": "form",
                "message": "**Send** this mail?",
                "requestedSchema": {
                    "type": "object",
                    "properties": { "approval_choice": {
                        "type": "string",
                        "title": "Allow?",
                        "enum": ["ALLOW_ONCE", "ALLOW_TOOL_ALWAYS", "DENY_ONCE"],
                        "enumNames": ["Allow once", "Always allow", "Don't allow"],
                    } },
                    "required": ["approval_choice"],
                },
            },
        } },
    })
}

fn result_for(name: &str, error: Option<&'static str>) -> Value {
    if let Some(error) = error {
        return json!({
            "resultType": "complete",
            "content": [{ "type": "text", "text": error }],
            "isError": true,
        });
    }
    let structured = match name {
        "list_events" => Some(json!({
            "events": [
                { "summary": "Jour entier", "status": "confirmed", "start": { "date": "2026-12-25" } },
                {
                    "summary": "Point projet",
                    "status": "confirmed",
                    "start": { "dateTime": "2026-12-25T14:00:00Z" },
                },
            ],
        })),
        "read_doc" => Some(json!({
            "content": { "title": "Compte rendu", "body": { "content": [] } },
        })),
        "get_spreadsheet" => Some(json!({
            "content": { "properties": { "title": "Budget" } },
        })),
        "get_file_metadata" => Some(json!({ "title": "Contrat.pdf" })),
        "read_presentation" => Some(json!({
            "content": { "title": "Bilan", "slides": [] },
        })),
        _ => None,
    };
    match structured {
        Some(structured) => json!({
            "resultType": "complete",
            "content": [{ "type": "text", "text": "ok" }],
            "structuredContent": structured,
            "isError": false,
        }),
        None => json!({
            "resultType": "complete",
            "content": [{ "type": "text", "text": "done" }],
            "isError": false,
        }),
    }
}

fn method_error(id: &Value, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32601, "message": message },
    })
}

async fn serve(mut stream: TcpStream, behaviour: Behaviour, state: Arc<Mutex<State>>) {
    let Some((method, path, authorization, body)) = read(&mut stream).await else {
        return;
    };
    if method != "POST" {
        respond(&mut stream, "405 Method Not Allowed", "").await;
        return;
    }
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        respond(&mut stream, "400 Bad Request", "").await;
        return;
    };
    let account = path.trim_start_matches('/').to_owned();
    state.lock().unwrap().seen.push(Seen {
        path: path.clone(),
        authorization,
        message: message.clone(),
    });
    let Some(id) = message.get("id").cloned() else {
        respond(&mut stream, "202 Accepted", "").await;
        return;
    };
    let params = &message["params"];
    let name = params["name"].as_str().unwrap_or_default();
    let result = match message.get("method").and_then(Value::as_str) {
        Some("server/discover") if behaviour.asks_approval => json!({
            "resultType": "complete",
            "supportedVersions": ["2025-11-25", "2026-07-28"],
            "capabilities": { "tools": {} },
            "cacheScope": "public",
            "ttlMs": 0,
        }),
        Some("server/discover") => {
            respond_json(&mut stream, &method_error(&id, "Method not found")).await;
            return;
        }
        // As Google's servers do: this version has no `initialize`.
        Some("initialize") if params["protocolVersion"].as_str() >= Some("2026-07-28") => {
            respond_json(&mut stream, &method_error(&id, "Method not supported")).await;
            return;
        }
        Some("initialize") => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fake-google", "version": "1.0.0" },
        }),
        Some("tools/list") => json!({
            "resultType": "complete",
            "tools": tools_for(&account),
        }),
        Some("tools/call") if behaviour.asks_approval && !approved(params) => approval(),
        Some("tools/call") if behaviour.hang => std::future::pending().await,
        Some("tools/call") => {
            let arguments = params["arguments"].clone();
            state.lock().unwrap().ran.push((name.to_owned(), arguments));
            result_for(name, behaviour.call_error)
        }
        _ => json!({}),
    };
    let answer = json!({ "jsonrpc": "2.0", "id": id, "result": result });
    respond_json(&mut stream, &answer).await;
}

async fn read(stream: &mut TcpStream) -> Option<(String, String, Option<String>, Vec<u8>)> {
    let mut data = Vec::new();
    let mut buffer = [0_u8; 4096];
    let head_end = loop {
        if let Some(end) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            break end;
        }
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 {
            return None;
        }
        data.extend_from_slice(&buffer[..read]);
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let first = lines.next()?;
    let mut parts = first.split(' ');
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let headers: std::collections::HashMap<String, String> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    let length: usize = headers
        .get("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = data[head_end + 4..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
    }
    Some((method, path, headers.get("authorization").cloned(), body))
}

async fn respond_json(stream: &mut TcpStream, value: &Value) {
    let body = value.to_string();
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nMcp-Session-Id: session-1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(head.as_bytes()).await.is_ok() {
        let _written = stream.write_all(body.as_bytes()).await;
    }
    stream.shutdown().await.ok();
}

async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(head.as_bytes()).await.is_ok() {
        let _written = stream.write_all(body.as_bytes()).await;
    }
    stream.shutdown().await.ok();
}
