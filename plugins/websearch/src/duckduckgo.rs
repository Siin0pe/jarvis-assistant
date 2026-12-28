//! `DuckDuckGo`'s HTML endpoint: one request, its block detection and its
//! results.

use std::collections::HashSet;
use std::time::Duration;

use dom_smoothie::dom_query::Document;
use jarvis_protocol::Lang;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, ORIGIN, REFERER};
use url::Url;

use crate::body::{content_type, decode, one_line, read_limited};
use crate::config::{self, MAX_RESULTS};
use crate::{Error, SearchHit};

/// Posts `query` to the HTML endpoint at `endpoint`, as its own search form
/// does, and reads the first page of results.
///
/// # Errors
///
/// [`Error::Blocked`] when the engine's anomaly challenge or rate limit
/// answers; [`Error::Status`] for another non-success status;
/// [`Error::Request`] when the request fails or takes past `timeout`.
pub(crate) async fn search(
    client: &reqwest::Client,
    endpoint: &Url,
    query: &str,
    lang: Lang,
    timeout: Duration,
    max_bytes: usize,
) -> Result<Vec<SearchHit>, Error> {
    // A browser posting the form sends its page as origin and referrer.
    let origin = endpoint.origin().ascii_serialization();
    let response = client
        // reqwest takes the address by value; the engine keeps its endpoint.
        .post(endpoint.clone())
        .timeout(timeout)
        .header(ACCEPT, "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8")
        .header(ACCEPT_LANGUAGE, config::accept_language(lang))
        .header(ORIGIN, origin.as_str())
        .header(REFERER, format!("{origin}/"))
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
    let (body, _cut) = read_limited(response, max_bytes).await?;
    let html = decode(&body, kind.as_ref());
    if is_challenge(&html) {
        return Err(Error::Blocked {
            status: status.as_u16(),
        });
    }
    Ok(parse_results(&html))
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
            .map_or_default(|node| one_line(&node.text()));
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
        // A copy: the attribute stays in the page's tree.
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
