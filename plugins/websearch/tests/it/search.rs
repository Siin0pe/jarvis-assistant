//! `websearch.search`: the `DuckDuckGo` HTML page and its results, the one
//! try of a search and the pace between searches. Every test uses a local
//! fake server, never the network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use crate::support::http::{FakeServer, Response};

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::Lang;
use jarvis_websearch::{Config, Error, SearchFailure, WebSearch, browser_search_url};
use tokio::time::Instant;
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

/// The pace of the tests: short, so it does not slow the suite.
const INTERVAL: Duration = Duration::from_millis(20);

/// An engine whose endpoint is a path of `server`.
fn engine(server: &FakeServer) -> WebSearch {
    engine_with(server, |_config| {})
}

fn engine_with(server: &FakeServer, adjust: impl FnOnce(&mut Config)) -> WebSearch {
    let mut config = Config::duckduckgo().expect("the default configuration");
    config.search_endpoint = Url::parse(&server.url("/html/")).expect("the fake address");
    config.search_interval = INTERVAL;
    adjust(&mut config);
    WebSearch::new(config).expect("the client builds")
}

#[tokio::test]
async fn a_search_posts_the_query_and_reads_its_results() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let hits = engine(&server)
        .search("rust book & tests", Lang::Fr)
        .await
        .expect("the search succeeds");

    assert_eq!(hits.len(), 2, "{hits:?}");
    assert_eq!(hits[0].title, "The Rust Book");
    assert_eq!(hits[0].url, "https://doc.rust-lang.org/book/");
    assert_eq!(
        hits[0].snippet,
        "The official Rust book, from start to finish."
    );
    assert_eq!(hits[1].title, "Direct & result");
    assert_eq!(hits[1].url, "https://example.org/direct?a=1&b=2");
    assert_eq!(hits[1].snippet, "A direct result.");

    let request = server.requests().pop().expect("one request");
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/html/");
    let form: HashMap<String, String> = url::form_urlencoded::parse(request.body.as_bytes())
        .into_owned()
        .collect();
    assert_eq!(form.get("q").map(String::as_str), Some("rust book & tests"));
    assert_eq!(form.get("b").map(String::as_str), Some(""));
    // Sent as the endpoint's own form is sent by a browser.
    let origin = server.url("");
    assert_eq!(request.headers.get("origin"), Some(&origin));
    assert_eq!(request.headers.get("referer"), Some(&format!("{origin}/")));
    assert!(
        request
            .headers
            .get("accept-language")
            .is_some_and(|value| value.starts_with("fr")),
        "{:?}",
        request.headers
    );
    assert!(
        request
            .headers
            .get("user-agent")
            .is_some_and(|value| value.starts_with("Mozilla/5.0")),
        "{:?}",
        request.headers
    );
}

#[tokio::test]
async fn a_refused_search_is_one_request_and_says_why() {
    for (answer, why) in [
        (
            Response::status(202).typed("text/html"),
            SearchFailure::Blocked,
        ),
        (Response::html(CHALLENGE), SearchFailure::Blocked),
        (Response::status(429), SearchFailure::Blocked),
        (Response::status(503), SearchFailure::Status(503)),
    ] {
        let server = FakeServer::start(move |_request| answer.clone()).await;
        let error = engine(&server)
            .search("rust", Lang::Fr)
            .await
            .expect_err("the engine refuses");
        assert!(
            matches!(error, Error::Unavailable(failure) if failure == why),
            "{error}"
        );
        assert_eq!(server.requests().len(), 1);
    }
}

#[tokio::test]
async fn a_slow_engine_is_given_up_after_one_request() {
    let server =
        FakeServer::start(|_request| Response::html(RESULTS).delayed(Duration::from_secs(5))).await;
    let engine = engine_with(&server, |config| {
        config.search_timeout = Duration::from_millis(300);
    });
    let error = engine
        .search("rust", Lang::Fr)
        .await
        .expect_err("the engine does not answer in time");
    assert!(
        matches!(error, Error::Unavailable(SearchFailure::Slow)),
        "{error}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn searches_in_a_row_are_spaced_by_the_pace() {
    let interval = Duration::from_millis(300);
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let engine = engine_with(&server, |config| config.search_interval = interval);
    let started = Instant::now();
    for _ in 0..3 {
        engine
            .search("rust", Lang::Fr)
            .await
            .expect("the search succeeds");
    }
    // Three requests: the second and the third each wait for their slot.
    assert!(started.elapsed() >= interval * 2, "{:?}", started.elapsed());
    assert_eq!(server.requests().len(), 3);
}

#[tokio::test]
async fn two_concurrent_searches_keep_the_default_two_second_pace() {
    let arrivals = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let recorded = Arc::clone(&arrivals);
    let server = FakeServer::start(move |_request| {
        recorded.lock().push(Instant::now());
        Response::html(RESULTS)
    })
    .await;
    let mut config = Config::duckduckgo().expect("the default configuration");
    let default_interval = config.search_interval;
    assert_eq!(default_interval, Duration::from_secs(2));
    config.search_endpoint = Url::parse(&server.url("/html/")).expect("the fake address");
    config = config.with_private_addresses_for_tests();
    let engine = WebSearch::new(config).expect("the client builds");

    let started = Instant::now();
    let (first, second) = tokio::join!(
        engine.search("rust", Lang::Fr),
        engine.search("tauri", Lang::Fr),
    );
    first.expect("first search succeeds");
    second.expect("second search succeeds");

    let times = arrivals.lock().clone();
    assert_eq!(times.len(), 2);
    // The second slot cannot leave until `default_interval` after the first,
    // which started at or after `started`.
    assert!(
        started.elapsed() >= default_interval,
        "elapsed {:?} < {default_interval:?}",
        started.elapsed()
    );
    assert!(
        times[1].duration_since(started) >= default_interval,
        "second request arrived at {:?} < {default_interval:?}",
        times[1].duration_since(started)
    );
}

#[tokio::test]
async fn a_search_whose_turn_comes_past_the_budget_sends_nothing() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let engine = engine_with(&server, |config| {
        config.search_interval = Duration::from_secs(10);
        config.search_budget = Duration::from_secs(5);
    });
    engine
        .search("first", Lang::Fr)
        .await
        .expect("the first search has its turn");
    let error = engine
        .search("second", Lang::Fr)
        .await
        .expect_err("its turn is past the budget");
    assert!(
        matches!(error, Error::Unavailable(SearchFailure::Slow)),
        "{error}"
    );
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_search_without_results_is_not_a_failure() {
    let empty = r#"<html><body><div class="no-results">No results.</div></body></html>"#;
    let server = FakeServer::start(move |_request| Response::html(empty)).await;
    let hits = engine(&server)
        .search("nothing at all", Lang::Fr)
        .await
        .expect("an empty page is a result");
    assert_eq!(hits, Vec::new());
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
        .search("  ", Lang::Fr)
        .await
        .expect_err("an empty query is refused");
    assert!(matches!(error, Error::EmptyQuery), "{error}");
    assert_eq!(server.requests(), Vec::new());
}

#[tokio::test]
async fn a_query_past_the_call_rule_is_refused() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let error = engine(&server)
        .search(&"a".repeat(401), Lang::Fr)
        .await
        .expect_err("a 401-character query is refused");
    assert!(matches!(error, Error::QueryTooLong), "{error}");
    assert_eq!(server.requests(), Vec::new());
}
