//! `websearch.search`: the `DuckDuckGo` HTML page and its results (JAR-24).

use std::collections::HashSet;

use dom_smoothie::dom_query::Document;
use reqwest::StatusCode;
use url::Url;

use crate::client::{content_type, decode, one_line, read_limited};
use crate::config::{MAX_QUERY_CHARS, MAX_RESULTS};
use crate::{Error, WebSearch};

/// One page `DuckDuckGo` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    /// Its title, as the engine shows it.
    pub title: String,
    /// Its address, the redirect decoded.
    pub url: String,
    /// The snippet under it, when the engine gives one.
    pub snippet: String,
}

/// What a search found: the first page of results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchReport {
    /// The results, in the engine's order, one address once.
    pub hits: Vec<SearchHit>,
}

impl SearchReport {
    /// Whether the engine found nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

impl WebSearch {
    /// Searches `query` on the configured `DuckDuckGo` HTML endpoint.
    ///
    /// # Errors
    ///
    /// [`Error::EmptyQuery`] or [`Error::QueryTooLong`] before any request;
    /// [`Error::Blocked`] when the engine's anomaly challenge answers;
    /// [`Error::Status`] for another non-success status; [`Error::Request`]
    /// when the request fails or takes longer than the tool's timeout.
    pub async fn search(&self, query: &str) -> Result<SearchReport, Error> {
        let query = query.trim();
        if query.is_empty() {
            return Err(Error::EmptyQuery);
        }
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(Error::QueryTooLong);
        }
        let response = self
            .client
            .post(self.config.search_endpoint.clone())
            .header(
                reqwest::header::ACCEPT,
                "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8",
            )
            .form(&[("q", query), ("b", "")])
            .send()
            .await?;
        let status = response.status();
        // DuckDuckGo's anti-automation answer: 202 with its challenge page.
        if status == StatusCode::ACCEPTED || status == StatusCode::TOO_MANY_REQUESTS {
            return Err(Error::Blocked {
                status: status.as_u16(),
            });
        }
        if !status.is_success() {
            return Err(Error::Status(status.as_u16()));
        }
        let kind = content_type(&response);
        let (body, _cut) = read_limited(response, self.config.max_page_bytes).await?;
        let html = decode(&body, kind.as_deref());
        if is_challenge(&html) {
            return Err(Error::Blocked {
                status: status.as_u16(),
            });
        }
        Ok(SearchReport {
            hits: parse_results(&html),
        })
    }
}

/// Whether this is `DuckDuckGo`'s anomaly challenge rather than a result
/// page served with status 200.
fn is_challenge(html: &str) -> bool {
    html.contains("id=\"challenge-form\"") || html.contains("anomaly.js")
}

/// The results of an HTML results page, advertisements skipped and one
/// address kept once.
fn parse_results(html: &str) -> Vec<SearchHit> {
    let document = Document::from(html);
    let mut seen = HashSet::new();
    let mut hits = Vec::new();
    for block in &document.select("div.result") {
        if block.has_class("result--ad") {
            continue;
        }
        let links = block.select("a.result__a");
        let Some(link) = links.nodes().first().copied() else {
            continue;
        };
        let Some(href) = link.attr("href") else {
            continue;
        };
        let Some(url) = result_url(&href) else {
            continue;
        };
        let title = one_line(&link.text());
        if title.is_empty() || !seen.insert(url.clone()) {
            continue;
        }
        let snippets = block.select(".result__snippet");
        let snippet = snippets
            .nodes()
            .first()
            .map(|node| one_line(&node.text()))
            .unwrap_or_default();
        hits.push(SearchHit {
            title,
            url,
            snippet,
        });
        if hits.len() == MAX_RESULTS {
            break;
        }
    }
    hits
}

/// The address a result link points at: `DuckDuckGo`'s `uddg` redirect
/// decoded, a direct address kept, anything but `http(s)` dropped.
fn result_url(href: &str) -> Option<String> {
    let absolute = if href.starts_with("//") {
        format!("https:{href}")
    } else if href.starts_with('/') {
        format!("https://duckduckgo.com{href}")
    } else {
        href.to_owned()
    };
    let url = Url::parse(&absolute).ok()?;
    let target = if is_redirect(&url) {
        let encoded = url
            .query_pairs()
            .find(|(name, _value)| name == "uddg")
            .map(|(_name, value)| value.into_owned())?;
        Url::parse(&encoded).ok()?
    } else {
        url
    };
    matches!(target.scheme(), "http" | "https").then(|| target.to_string())
}

/// Whether `url` is one of `DuckDuckGo`'s `/l/` redirects.
fn is_redirect(url: &Url) -> bool {
    url.host_str()
        .is_some_and(|host| host == "duckduckgo.com" || host.ends_with(".duckduckgo.com"))
        && url.path().starts_with("/l/")
}
