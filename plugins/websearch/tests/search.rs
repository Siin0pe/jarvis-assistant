//! `websearch.search`: the `DuckDuckGo` HTML page, its results and its
//! fallback when the engine refuses (JAR-24). Every test uses a local fake
//! server, never the network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]
#![allow(
    dead_code,
    reason = "each test file uses a different part of the fake server"
)]

#[path = "support/http.rs"]
mod http;

use std::collections::HashMap;

use http::{FakeServer, Response};
use jarvis_websearch::{Config, Error, WebSearch, browser_search_url};
use url::Url;

/// The markup `html.duckduckgo.com/html/` answers with: two results (one
/// through a `uddg` redirect), one advertisement and one duplicate.
const RESULTS: &str = r#"<!DOCTYPE html>
<html><body>
<div id="links" class="results">
  <div class="result results_links results_links_deep web-result">
    <div class="links_main links_deep result__body">
      <h2 class="result__title">
        <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fdoc.rust-lang.org%2Fbook%2F&amp;rut=abc">The Rust <b>Book</b></a>
      </h2>
      <a class="result__snippet" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fdoc.rust-lang.org%2Fbook%2F">The official <b>Rust</b> book, from start to finish.</a>
    </div>
  </div>
  <div class="result result--ad">
    <h2><a class="result__a" href="https://duckduckgo.com/y.js?ad_provider=bing">Sponsored</a></h2>
    <a class="result__snippet">An advertisement.</a>
  </div>
  <div class="result results_links">
    <h2><a class="result__a" href="https://example.org/direct?a=1&amp;b=2">Direct &amp; result</a></h2>
    <div class="result__snippet">A <b>direct</b> result.</div>
  </div>
  <div class="result results_links">
    <h2><a class="result__a" href="https://example.org/direct?a=1&amp;b=2">The same page again</a></h2>
    <div class="result__snippet">A duplicate.</div>
  </div>
</div>
</body></html>"#;

/// The page `DuckDuckGo` serves to a client it does not believe is a browser.
const CHALLENGE: &str = r#"<html><body>
<form id="challenge-form" action="//duckduckgo.com/anomaly.js" method="POST"></form>
</body></html>"#;

fn engine(server: &FakeServer) -> WebSearch {
    let mut config = Config::duckduckgo().expect("the default configuration");
    config.search_endpoint = Url::parse(&server.url("/html/")).expect("the fake address");
    WebSearch::new(config).expect("the client builds")
}

#[tokio::test]
async fn a_search_posts_the_query_and_reads_its_results() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let report = engine(&server)
        .search("rust book & tests")
        .await
        .expect("the search succeeds");

    assert_eq!(report.hits.len(), 2, "{:?}", report.hits);
    assert_eq!(report.hits[0].title, "The Rust Book");
    assert_eq!(report.hits[0].url, "https://doc.rust-lang.org/book/");
    assert_eq!(
        report.hits[0].snippet,
        "The official Rust book, from start to finish."
    );
    assert_eq!(report.hits[1].title, "Direct & result");
    assert_eq!(report.hits[1].url, "https://example.org/direct?a=1&b=2");
    assert_eq!(report.hits[1].snippet, "A direct result.");

    let request = server.requests().pop().expect("one request");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/html/");
    let form: HashMap<String, String> = url::form_urlencoded::parse(request.body.as_bytes())
        .into_owned()
        .collect();
    assert_eq!(form.get("q").map(String::as_str), Some("rust book & tests"));
    assert_eq!(form.get("b").map(String::as_str), Some(""));
}

#[tokio::test]
async fn a_refused_search_is_reported_as_blocked() {
    let server = FakeServer::start(|_request| Response::status(202).typed("text/html")).await;
    let error = engine(&server)
        .search("rust")
        .await
        .expect_err("a 202 is a block");
    assert!(matches!(error, Error::Blocked { status: 202 }), "{error}");
}

#[tokio::test]
async fn a_challenge_page_with_status_200_is_also_a_block() {
    let server = FakeServer::start(|_request| Response::html(CHALLENGE)).await;
    let error = engine(&server)
        .search("rust")
        .await
        .expect_err("the challenge is a block");
    assert!(matches!(error, Error::Blocked { status: 200 }), "{error}");
}

#[tokio::test]
async fn a_search_without_results_is_not_a_failure() {
    let empty = r#"<html><body><div class="no-results">No results.</div></body></html>"#;
    let server = FakeServer::start(move |_request| Response::html(empty)).await;
    let report = engine(&server)
        .search("nothing at all")
        .await
        .expect("an empty page is a result");
    assert_eq!(report.hits, Vec::new());
}

#[tokio::test]
async fn the_browser_fallback_carries_the_query() {
    let url = Url::parse(&browser_search_url("café au lait & thé")).expect("a valid address");
    assert_eq!(url.host_str(), Some("duckduckgo.com"));
    assert_eq!(url.path(), "/");
    let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
    assert_eq!(
        query.get("q").map(String::as_str),
        Some("café au lait & thé")
    );
}

#[tokio::test]
async fn an_empty_query_is_refused_before_any_request() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let error = engine(&server)
        .search("  ")
        .await
        .expect_err("an empty query is refused");
    assert!(matches!(error, Error::EmptyQuery), "{error}");
    assert_eq!(server.requests(), Vec::new());
}

#[tokio::test]
async fn a_query_past_the_call_rule_is_refused() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let error = engine(&server)
        .search(&"a".repeat(401))
        .await
        .expect_err("a 401-character query is refused");
    assert!(matches!(error, Error::QueryTooLong), "{error}");
    assert_eq!(server.requests(), Vec::new());
}
