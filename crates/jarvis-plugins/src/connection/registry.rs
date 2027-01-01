//! [`McpRegistry`]: the official registry of MCP servers
//! (`registry.modelcontextprotocol.io`, ADR-0238), read with
//! `GET /v0.1/servers`, in a bounded time and size.
//!
//! The registry is a third party's format, in preview: its unknown fields
//! are ignored, and an entry that lacks a field Jarvis reads is left out.

use std::collections::HashMap;
use std::error::Error;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::{RegistryEntry, RegistryError, RegistryRemote, ServerRegistry};
use reqwest::Client;
use reqwest::redirect::Policy;
use serde::Deserialize;
use serde_json::Value;
use url::Url;

/// The official registry's list of servers.
const REGISTRY_URL: &str = "https://registry.modelcontextprotocol.io/v0.1/servers";

/// How long the whole request may take: a web search's (`docs/rules/numbers.md`).
const TIMEOUT: Duration = Duration::from_secs(8);

/// The most read of an answer: a web page's (`docs/rules/numbers.md`).
const ANSWER_MAX_BYTES: usize = 2 * 1024 * 1024;

/// The most entries asked for: the most the registry gives in one page.
const LIMIT: &str = "100";

/// The key of the registry's own data about an entry.
const OFFICIAL_META: &str = "io.modelcontextprotocol.registry/official";

/// The public registry of MCP servers.
#[derive(Debug, Clone)]
pub struct McpRegistry {
    address: String,
}

impl Default for McpRegistry {
    fn default() -> Self {
        Self::at(REGISTRY_URL)
    }
}

impl McpRegistry {
    /// The registry whose list is at `address`: a test's fake.
    #[must_use]
    pub fn at(address: &str) -> Self {
        Self {
            // A copy: `default` lends a constant.
            address: address.to_owned(),
        }
    }

    /// The body of the answer for `name`.
    async fn body(&self, name: &str) -> Result<Vec<u8>, RegistryError> {
        let url = Url::parse_with_params(
            &self.address,
            [("search", name), ("version", "latest"), ("limit", LIMIT)],
        )
        .map_err(|err| failed(format!("the registry's address is unreadable: {err}")))?;
        // No redirect: the service's name goes to the registry alone.
        let client = Client::builder()
            .timeout(TIMEOUT)
            .redirect(Policy::none())
            .https_only(url.scheme() == "https")
            .build()
            .map_err(|err| failed(format!("the HTTP client cannot be built: {err}")))?;
        // The URL of an error holds the name searched: it is left out.
        let unreachable = |err: reqwest::Error| failed(causes(&err.without_url()));
        let mut response = client.get(url).send().await.map_err(unreachable)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(failed(format!("it answered {}", response.status())));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
            if body.len() + chunk.len() > ANSWER_MAX_BYTES {
                return Err(failed("its answer is too large".to_owned()));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

#[async_trait]
impl ServerRegistry for McpRegistry {
    async fn search(&self, name: &str) -> Result<Vec<RegistryEntry>, RegistryError> {
        read(&self.body(name).await?)
    }
}

/// `err` and what caused it: reqwest's own message says only that the
/// request failed.
fn causes(err: &dyn Error) -> String {
    let mut told = err.to_string();
    let mut next = err.source();
    while let Some(cause) = next {
        told = format!("{told}: {cause}");
        next = cause.source();
    }
    told
}

fn failed(detail: String) -> RegistryError {
    RegistryError { detail }
}

#[derive(Deserialize)]
struct List {
    /// `null` when the list is empty, as the registry's schema allows.
    servers: Option<Vec<Value>>,
    /// Required by the schema: an answer without it is no list.
    #[serde(rename = "metadata")]
    _metadata: Value,
}

#[derive(Deserialize)]
struct Listed {
    server: Server,
    #[serde(rename = "_meta")]
    meta: HashMap<String, Value>,
}

#[derive(Deserialize)]
struct Server {
    name: String,
    title: Option<String>,
    remotes: Option<Vec<Remote>>,
}

#[derive(Deserialize)]
struct Official {
    status: String,
}

#[derive(Deserialize)]
struct Remote {
    #[serde(rename = "type")]
    transport: String,
    url: Option<String>,
    headers: Option<Vec<Header>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    is_required: Option<bool>,
}

/// The entries of `body`. serde's message may quote the answer, so an error
/// gives its place only.
fn read(body: &[u8]) -> Result<Vec<RegistryEntry>, RegistryError> {
    let list: List = serde_json::from_slice(body).map_err(|err| {
        failed(format!(
            "its answer is not a list ({:?} at line {}, column {})",
            err.classify(),
            err.line(),
            err.column()
        ))
    })?;
    Ok(list
        .servers
        .unwrap_or_default()
        .into_iter()
        .filter_map(entry)
        .collect())
}

/// `value` as an entry, `None` when a field Jarvis reads is missing.
fn entry(value: Value) -> Option<RegistryEntry> {
    let mut listed: Listed = serde_json::from_value(value).ok()?;
    let official: Official = serde_json::from_value(listed.meta.remove(OFFICIAL_META)?).ok()?;
    let remotes = listed
        .server
        .remotes
        .unwrap_or_default()
        .into_iter()
        .filter_map(|remote| {
            Some(RegistryRemote {
                streamable_http: remote.transport == "streamable-http",
                url: remote.url?,
                needs_header: remote
                    .headers
                    .unwrap_or_default()
                    .iter()
                    .any(|header| header.is_required == Some(true)),
            })
        })
        .collect();
    Some(RegistryEntry {
        name: listed.server.name,
        title: listed.server.title,
        active: official.status == "active",
        remotes,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{OFFICIAL_META, RegistryEntry, RegistryRemote, Value, read};

    fn listed(server: &Value, status: &str) -> Value {
        json!({
            "server": server,
            "_meta": { OFFICIAL_META: { "status": status, "isLatest": true } },
        })
    }

    #[test]
    fn an_entry_is_read_and_its_unknown_fields_ignored() {
        let server = json!({
            "name": "com.example/mcp",
            "description": "text of the publisher",
            "somethingNew": 1,
            "remotes": [
                { "type": "streamable-http", "url": "https://mcp.example.com/mcp",
                  "headers": [{ "name": "X-Optional", "isSecret": true }] },
                { "type": "sse", "url": "https://mcp.example.com/sse",
                  "headers": [{ "name": "Authorization", "isRequired": true }] },
            ],
        });
        let body = json!({ "servers": [listed(&server, "active")], "metadata": { "count": 1 } });
        let entries = read(body.to_string().as_bytes()).unwrap();
        assert_eq!(
            entries,
            [RegistryEntry {
                name: "com.example/mcp".to_owned(),
                title: None,
                active: true,
                remotes: vec![
                    RegistryRemote {
                        streamable_http: true,
                        url: "https://mcp.example.com/mcp".to_owned(),
                        needs_header: false,
                    },
                    RegistryRemote {
                        streamable_http: false,
                        url: "https://mcp.example.com/sse".to_owned(),
                        needs_header: true,
                    },
                ],
            }]
        );
    }

    #[test]
    fn an_entry_without_a_required_field_is_left_out() {
        let body = json!({
            "servers": [
                listed(&json!({ "title": "no name" }), "active"),
                { "server": { "name": "com.example/no-status" }, "_meta": {} },
                listed(&json!({ "name": "com.example/old" }), "deprecated"),
            ],
            "metadata": { "count": 3 },
        });
        let entries = read(body.to_string().as_bytes()).unwrap();
        let kept: Vec<(&str, bool)> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.active))
            .collect();
        assert_eq!(kept, [("com.example/old", false)]);
    }

    #[test]
    fn an_answer_that_is_no_list_is_an_error_that_quotes_nothing() {
        for body in ["<html>secret-word", "{\"servers\": []}", "\"secret-word\""] {
            let err = read(body.as_bytes()).expect_err(body);
            assert!(!err.detail.contains("secret-word"), "{}", err.detail);
        }
        assert_eq!(
            read(b"{\"servers\": null, \"metadata\": {}}").unwrap(),
            [] as [RegistryEntry; 0]
        );
    }
}
