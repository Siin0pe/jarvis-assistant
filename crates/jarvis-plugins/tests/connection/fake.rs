//! A fake MCP server online and its fake authorization server, on one
//! loopback port: protected resource metadata (RFC 9728), authorization
//! server metadata (RFC 8414), dynamic registration (RFC 7591), the
//! authorization and token endpoints, and the MCP endpoint over Streamable
//! HTTP answering in JSON. One request per connection.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// The token the fake authorization server gives.
pub(crate) const ACCESS_TOKEN: &str = "token-1";

/// The only tool of the fake server.
pub(crate) const TOOL: &str = "agenda.today";

/// The client registered by hand with a fake that registers none.
pub(crate) const CLIENT_ID: &str = "client-9";
/// Its secret.
pub(crate) const CLIENT_SECRET: &str = "secret-9";
/// Both, as HTTP Basic authentication carries them.
const CLIENT_BASIC: &str = "Basic Y2xpZW50LTk6c2VjcmV0LTk=";

/// Which of Google's two endpoints the fake is like.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Endpoint {
    /// It opens with `initialize` and asks nothing.
    #[default]
    AsksNothing,
    /// It speaks 2026-07-28 and asks an approval before every call.
    AsksApproval,
}

/// How the fake answers `get_file_metadata` (ADR-0145).
#[derive(Debug, Default, Clone)]
pub(crate) enum MetadataReply {
    /// Answers text with no `structuredContent`.
    #[default]
    Missing,
    /// Answers this JSON in `structuredContent`.
    Structured(Value),
    /// Holds the call open without answering.
    Hang,
}

/// How the fake behaves, and what it saw.
#[derive(Debug, Default)]
pub(crate) struct Behaviour {
    /// The MCP endpoint answers 401 without the access token.
    pub(crate) requires_token: bool,
    /// The authorization endpoint answers `error=access_denied`.
    pub(crate) refuses: bool,
    /// The authorization server registers no client and wants
    /// [`CLIENT_ID`] and [`CLIENT_SECRET`] for every token.
    pub(crate) registers_none: bool,
    /// Every tool call fails with this text.
    pub(crate) call_error: Option<&'static str>,
    /// How it opens, and whether it asks an approval.
    pub(crate) endpoint: Endpoint,
    /// The calls that ran (their arguments and tool names).
    pub(crate) ran: Vec<Value>,
    pub(crate) ran_names: Vec<String>,
    /// Custom `tools/list` entries; empty uses `[TOOL]`.
    pub(crate) tools: Vec<Value>,
    /// How long a token lasts, an hour when `None`.
    pub(crate) token_lifetime: Option<Duration>,
    /// The `Authorization` headers the MCP endpoint received.
    pub(crate) authorizations: Vec<Option<String>>,
    /// The token requests' `grant_type`s.
    pub(crate) grants: Vec<String>,
    /// Where `/moved` sends its requests, with a 307.
    pub(crate) moved_to: Option<String>,
    /// Metadata tool name (`get_file_metadata` by default) and its reply.
    pub(crate) metadata_tool: Option<&'static str>,
    pub(crate) metadata: MetadataReply,
    /// What `/profile` answers to the access token; 403 when `None`.
    pub(crate) profile: Option<Value>,
}

/// A running fake.
pub(crate) struct Fake {
    /// `http://127.0.0.1:<port>`.
    pub(crate) base: String,
    /// What it does and saw.
    pub(crate) behaviour: Arc<Mutex<Behaviour>>,
}

impl Fake {
    /// Starts a fake on a free port.
    pub(crate) async fn start(behaviour: Behaviour) -> Self {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0").await else {
            panic!("the fake server has no loopback port");
        };
        let Ok(address) = listener.local_addr() else {
            panic!("the fake server's port has no address");
        };
        let base = format!("http://{address}");
        let behaviour = Arc::new(Mutex::new(behaviour));
        let shared = Arc::clone(&behaviour);
        let origin = base.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, origin.clone(), Arc::clone(&shared)));
            }
        });
        Self { base, behaviour }
    }

    /// The MCP endpoint.
    pub(crate) fn mcp(&self) -> String {
        format!("{}/mcp", self.base)
    }
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

async fn read_request(stream: &mut TcpStream) -> Option<Request> {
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
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_owned();
    let target = first.next()?.to_owned();
    let headers: HashMap<String, String> = lines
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
    let url = reqwest::Url::parse(&format!("http://fake{target}")).ok()?;
    let query = url.query_pairs().into_owned().collect();
    Some(Request {
        method,
        path: url.path().to_owned(),
        query,
        headers,
        body,
    })
}

async fn respond(stream: &mut TcpStream, status: &str, headers: &[(&str, String)], body: &str) {
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in headers {
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    // A client that left early changes nothing: the test reads its side.
    if stream.write_all(head.as_bytes()).await.is_ok()
        && stream.write_all(body.as_bytes()).await.is_ok()
    {
        stream.shutdown().await.ok();
    }
}

async fn json(stream: &mut TcpStream, status: &str, value: &Value, extra: &[(&str, String)]) {
    let mut headers = vec![("Content-Type", "application/json".to_owned())];
    headers.extend(extra.iter().cloned());
    respond(stream, status, &headers, &value.to_string()).await;
}

async fn serve(mut stream: TcpStream, base: String, behaviour: Arc<Mutex<Behaviour>>) {
    let Some(request) = read_request(&mut stream).await else {
        return;
    };
    let moved_to = behaviour.lock().moved_to.clone();
    if request.path == "/moved"
        && let Some(location) = moved_to
    {
        let headers = [("Location", location)];
        respond(&mut stream, "307 Temporary Redirect", &headers, "").await;
        return;
    }
    match (request.method.as_str(), request.path.as_str()) {
        (
            "GET",
            "/.well-known/oauth-protected-resource/mcp" | "/.well-known/oauth-protected-resource",
        ) => {
            let metadata = json!({
                "resource": format!("{base}/mcp"),
                "authorization_servers": [base],
                "scopes_supported": ["agenda.read"],
            });
            json(&mut stream, "200 OK", &metadata, &[]).await;
        }
        ("GET", "/.well-known/oauth-authorization-server") => {
            let mut metadata = json!({
                "issuer": base,
                "authorization_endpoint": format!("{base}/authorize"),
                "token_endpoint": format!("{base}/token"),
                "registration_endpoint": format!("{base}/register"),
                "response_types_supported": ["code"],
                "grant_types_supported": ["authorization_code", "refresh_token"],
                "code_challenge_methods_supported": ["S256"],
                "scopes_supported": ["agenda.read"],
            });
            if behaviour.lock().registers_none {
                metadata["registration_endpoint"] = Value::Null;
            }
            json(&mut stream, "200 OK", &metadata, &[]).await;
        }
        ("POST", "/register") => {
            let asked: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
            let registered = json!({
                "client_id": "client-1",
                "redirect_uris": asked.get("redirect_uris").cloned().unwrap_or(json!([])),
                "token_endpoint_auth_method": "none",
            });
            json(&mut stream, "201 Created", &registered, &[]).await;
        }
        ("GET", "/authorize") => authorize(&mut stream, &request, &base, &behaviour).await,
        ("POST", "/token") => token(&mut stream, &request, &behaviour).await,
        ("POST", "/mcp") => mcp(&mut stream, &request, &base, &behaviour).await,
        ("GET", "/profile") => {
            let expected = format!("Bearer {ACCESS_TOKEN}");
            let signed = request.headers.get("authorization") == Some(&expected);
            let profile = behaviour.lock().profile.clone().filter(|_| signed);
            match profile {
                Some(profile) => json(&mut stream, "200 OK", &profile, &[]).await,
                None => respond(&mut stream, "403 Forbidden", &[], "").await,
            }
        }
        // No stream of server events, no session to delete.
        ("GET" | "DELETE", "/mcp") => respond(&mut stream, "405 Method Not Allowed", &[], "").await,
        _ => respond(&mut stream, "404 Not Found", &[], "").await,
    }
}

async fn authorize(
    stream: &mut TcpStream,
    request: &Request,
    base: &str,
    behaviour: &Mutex<Behaviour>,
) {
    let redirect = request
        .query
        .get("redirect_uri")
        .cloned()
        .unwrap_or_default();
    let state = request.query.get("state").cloned().unwrap_or_default();
    let Ok(mut location) = reqwest::Url::parse(&redirect) else {
        respond(stream, "400 Bad Request", &[], "").await;
        return;
    };
    if behaviour.lock().refuses {
        location
            .query_pairs_mut()
            .append_pair("error", "access_denied")
            .append_pair("state", &state);
    } else {
        location
            .query_pairs_mut()
            .append_pair("code", "code-1")
            .append_pair("state", &state)
            .append_pair("iss", base);
    }
    respond(
        stream,
        "302 Found",
        &[("Location", location.to_string())],
        "",
    )
    .await;
}

async fn token(stream: &mut TcpStream, request: &Request, behaviour: &Mutex<Behaviour>) {
    let Ok(body) = reqwest::Url::parse(&format!(
        "http://fake/?{}",
        String::from_utf8_lossy(&request.body)
    )) else {
        respond(stream, "400 Bad Request", &[], "").await;
        return;
    };
    let form: HashMap<String, String> = body.query_pairs().into_owned().collect();
    let grant = form.get("grant_type").cloned().unwrap_or_default();
    let (client_known, lifetime) = {
        let mut behaviour = behaviour.lock();
        behaviour.grants.push(grant.clone());
        let given = request.headers.get("authorization").map(String::as_str);
        (
            !behaviour.registers_none || given == Some(CLIENT_BASIC),
            behaviour
                .token_lifetime
                .unwrap_or(Duration::from_hours(1))
                .as_secs(),
        )
    };
    let valid = client_known
        && match grant.as_str() {
            "authorization_code" => {
                form.get("code").map(String::as_str) == Some("code-1")
                    && form.contains_key("code_verifier")
            }
            "refresh_token" => form.get("refresh_token").map(String::as_str) == Some("refresh-1"),
            _ => false,
        };
    if !valid {
        json(
            stream,
            "400 Bad Request",
            &json!({ "error": "invalid_grant" }),
            &[],
        )
        .await;
        return;
    }
    let tokens = json!({
        "access_token": ACCESS_TOKEN,
        "token_type": "Bearer",
        "expires_in": lifetime,
        "refresh_token": "refresh-1",
        "scope": "agenda.read",
        "id_token": "header.payload.signature",
    });
    json(stream, "200 OK", &tokens, &[]).await;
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

async fn metadata_call(behaviour: &Mutex<Behaviour>, call_error: Option<&'static str>) -> Value {
    let reply = behaviour.lock().metadata.clone();
    match reply {
        MetadataReply::Hang => std::future::pending().await,
        MetadataReply::Structured(structured) => json!({
            "resultType": "complete",
            "content": [{ "type": "text", "text": "metadata" }],
            "structuredContent": structured,
            "isError": call_error.is_some(),
        }),
        MetadataReply::Missing => json!({
            "resultType": "complete",
            "content": [{ "type": "text", "text": call_error.unwrap_or("missing") }],
            "isError": call_error.is_some(),
        }),
    }
}

fn tools_or_default(custom_tools: Vec<Value>) -> Vec<Value> {
    if !custom_tools.is_empty() {
        return custom_tools;
    }
    vec![json!({
        "name": TOOL,
        "description": "Today's events",
        "inputSchema": { "type": "object", "properties": {} },
    })]
}

async fn send_method_error(stream: &mut TcpStream, id: &Value, message: &str) {
    let error = json!({ "code": -32601, "message": message });
    let answer = json!({ "jsonrpc": "2.0", "id": id, "error": error });
    json(stream, "200 OK", &answer, &[]).await;
}

async fn mcp(stream: &mut TcpStream, request: &Request, base: &str, behaviour: &Mutex<Behaviour>) {
    let authorization = request.headers.get("authorization").cloned();
    let refused = {
        let mut behaviour = behaviour.lock();
        behaviour.authorizations.push(authorization.clone());
        behaviour.requires_token
            && authorization.as_deref() != Some(&format!("Bearer {ACCESS_TOKEN}"))
    };
    if refused {
        let challenge =
            format!("Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\"");
        respond(
            stream,
            "401 Unauthorized",
            &[("WWW-Authenticate", challenge)],
            "",
        )
        .await;
        return;
    }
    let message: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
    let Some(id) = message.get("id").cloned() else {
        respond(stream, "202 Accepted", &[], "").await;
        return;
    };
    let (call_error, asks_approval, metadata_tool, custom_tools) = {
        let behaviour = behaviour.lock();
        (
            behaviour.call_error,
            behaviour.endpoint == Endpoint::AsksApproval,
            behaviour.metadata_tool.unwrap_or("get_file_metadata"),
            behaviour.tools.clone(),
        )
    };
    let version = message["params"]["protocolVersion"].as_str();
    let call_name = message["params"]["name"].as_str();
    let result = match message.get("method").and_then(Value::as_str) {
        Some("server/discover") if asks_approval => json!({
            "resultType": "complete",
            "supportedVersions": ["2025-11-25", "2026-07-28"],
            "capabilities": { "tools": {} },
            "cacheScope": "public",
            "ttlMs": 0,
        }),
        Some("server/discover") => {
            send_method_error(stream, &id, "Method not found").await;
            return;
        }
        Some("tools/call") if call_name == Some(metadata_tool) => {
            metadata_call(behaviour, call_error).await
        }
        Some("tools/call") if asks_approval && !approved(&message["params"]) => approval(),
        // As Google's servers do: this version has no `initialize`.
        Some("initialize") if version >= Some("2026-07-28") => {
            send_method_error(stream, &id, "Method not supported").await;
            return;
        }
        Some("initialize") => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fake-agenda", "version": "1.0.0" },
        }),
        Some("tools/list") => json!({
            "resultType": "complete",
            "tools": tools_or_default(custom_tools),
        }),
        Some("tools/call") => {
            let mut behaviour = behaviour.lock();
            behaviour
                .ran_names
                .push(call_name.unwrap_or_default().to_owned());
            behaviour.ran.push(message["params"]["arguments"].clone());
            json!({
                "resultType": "complete",
                "content": [{ "type": "text", "text": call_error.unwrap_or("Dentiste à 9 h") }],
                "isError": call_error.is_some(),
            })
        }
        _ => json!({}),
    };
    let answer = json!({ "jsonrpc": "2.0", "id": id, "result": result });
    json(
        stream,
        "200 OK",
        &answer,
        &[("Mcp-Session-Id", "session-1".to_owned())],
    )
    .await;
}
