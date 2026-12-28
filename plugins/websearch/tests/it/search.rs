//! `websearch.search`: the `DuckDuckGo` HTML page and its results, the
//! second try, the Wikipedia fallback and the pace between searches. Every
//! test uses a local fake server, never the network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use crate::support::http::{FakeServer, Request, Response};

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use jarvis_protocol::Lang;
use jarvis_websearch::{Config, Error, SearchEngine, SearchFailure, WebSearch, browser_search_url};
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

/// What French Wikipedia's `list=search` answers in `formatversion=2`.
const WIKIPEDIA: &str = r#"{"batchcomplete":true,"continue":{"sroffset":10,"continue":"-||"},
"query":{"searchinfo":{"totalhits":206},"search":[
{"ns":0,"title":"Clavier d'ordinateur","pageid":8720,"snippet":"Un <span class=\"searchmatch\">clavier</span> ergonomique réduit la fatigue."},
{"ns":0,"title":"Ergonomie","pageid":4242,"snippet":""}]}}"#;

/// The pace of the tests: short, so a second try does not slow the suite.
const INTERVAL: Duration = Duration::from_millis(20);

/// An engine whose two endpoints are paths of `server`.
fn engine(server: &FakeServer) -> WebSearch {
    engine_with(server, |_config| {})
}

fn engine_with(server: &FakeServer, adjust: impl FnOnce(&mut Config)) -> WebSearch {
    let mut config = Config::duckduckgo().expect("the default configuration");
    config.search_endpoint = Url::parse(&server.url("/html/")).expect("the fake address");
    let fallback = Url::parse(&server.url("/w/api.php")).expect("the fake address");
    config.set_fallback_endpoint(fallback);
    config.search_interval = INTERVAL;
    adjust(&mut config);
    WebSearch::new(config).expect("the client builds")
}

/// Whether `request` went to the fallback.
fn to_wikipedia(request: &Request) -> bool {
    request.path.starts_with("/w/api.php")
}

/// The fallback's answer, and `first` for `DuckDuckGo`.
fn with_wikipedia(
    first: impl Fn() -> Response + Send + Sync + 'static,
) -> impl Fn(&Request) -> Response + Send + Sync + 'static {
    move |request| {
        if to_wikipedia(request) {
            Response::html(WIKIPEDIA).typed("application/json; charset=utf-8")
        } else {
            first()
        }
    }
}

#[tokio::test]
async fn a_search_posts_the_query_and_reads_its_results() {
    let server = FakeServer::start(|_request| Response::html(RESULTS)).await;
    let report = engine(&server)
        .search("rust book & tests", Lang::Fr)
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
async fn a_blocked_search_is_tried_again_then_asked_of_wikipedia() {
    let server =
        FakeServer::start(with_wikipedia(|| Response::status(202).typed("text/html"))).await;
    let report = engine(&server)
        .search("clavier ergonomique", Lang::Fr)
        .await
        .expect("the fallback answers");

    assert_eq!(report.engine, SearchEngine::Wikipedia);
    assert_eq!(report.refused, Some(SearchFailure::Blocked));
    assert_eq!(report.hits.len(), 2, "{:?}", report.hits);
    assert_eq!(report.hits[0].title, "Clavier d'ordinateur");
    assert_eq!(report.hits[0].url, server.url("/wiki/Clavier_d'ordinateur"));
    assert_eq!(
        report.hits[0].snippet,
        "Un clavier ergonomique réduit la fatigue."
    );
    assert_eq!(report.hits[1].snippet, "");

    let requests = server.requests();
    let paths: Vec<&str> = requests
        .iter()
        .map(|request| request.path.split('?').next().unwrap_or_default())
        .collect();
    assert_eq!(paths, ["/html/", "/html/", "/w/api.php"]);
    let fallback = &requests[2];
    assert_eq!(fallback.method, "GET");
    let query: HashMap<String, String> = Url::parse(&server.url(&fallback.path))
        .expect("the request's address")
        .query_pairs()
        .into_owned()
        .collect();
    assert_eq!(query.get("action").map(String::as_str), Some("query"));
    assert_eq!(query.get("list").map(String::as_str), Some("search"));
    assert_eq!(
        query.get("srsearch").map(String::as_str),
        Some("clavier ergonomique")
    );
    // Wikimedia's User-Agent policy: the client and a contact address.
    assert!(
        fallback
            .headers
            .get("user-agent")
            .is_some_and(|value| value.starts_with("Jarvis/") && value.contains("https://")),
        "{:?}",
        fallback.headers
    );
}

#[tokio::test]
async fn a_challenge_page_with_status_200_is_also_a_block() {
    let server = FakeServer::start(with_wikipedia(|| Response::html(CHALLENGE))).await;
    let report = engine(&server)
        .search("rust", Lang::Fr)
        .await
        .expect("the fallback answers");
    assert_eq!(report.engine, SearchEngine::Wikipedia);
    assert_eq!(report.refused, Some(SearchFailure::Blocked));
}

#[tokio::test]
async fn a_rate_limit_is_also_a_block() {
    let server = FakeServer::start(with_wikipedia(|| Response::status(429))).await;
    let report = engine(&server)
        .search("rust", Lang::Fr)
        .await
        .expect("the fallback answers");
    assert_eq!(report.refused, Some(SearchFailure::Blocked));
}

#[tokio::test]
async fn a_search_refused_once_succeeds_on_its_second_try() {
    let tries = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&tries);
    let server = FakeServer::start(move |request| {
        if to_wikipedia(request) {
            return Response::status(500);
        }
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            Response::status(202).typed("text/html")
        } else {
            Response::html(RESULTS)
        }
    })
    .await;
    let report = engine(&server)
        .search("rust book", Lang::Fr)
        .await
        .expect("the second try succeeds");
    assert_eq!(report.engine, SearchEngine::DuckDuckGo);
    assert_eq!(report.refused, None);
    assert_eq!(report.hits.len(), 2);
    assert_eq!(tries.load(Ordering::SeqCst), 2);
    assert!(
        server
            .requests()
            .iter()
            .all(|request| !to_wikipedia(request))
    );
}

#[tokio::test]
async fn a_slow_engine_is_given_up_for_wikipedia_within_the_budget() {
    let server = FakeServer::start(with_wikipedia(|| {
        Response::html(RESULTS).delayed(Duration::from_secs(5))
    }))
    .await;
    let engine = engine_with(&server, |config| {
        config.search_timeout = Duration::from_millis(300);
        config.search_budget = Duration::from_secs(2);
    });
    let started = Instant::now();
    let report = engine
        .search("rust", Lang::Fr)
        .await
        .expect("the fallback answers");
    assert_eq!(report.engine, SearchEngine::Wikipedia);
    assert_eq!(report.refused, Some(SearchFailure::Slow));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn neither_engine_answering_says_why_for_each() {
    let server = FakeServer::start(|request| {
        if to_wikipedia(request) {
            Response::status(503)
        } else {
            Response::status(202).typed("text/html")
        }
    })
    .await;
    let error = engine(&server)
        .search("rust", Lang::Fr)
        .await
        .expect_err("no engine answers");
    assert!(
        matches!(
            error,
            Error::Unavailable {
                first: SearchFailure::Blocked,
                fallback: SearchFailure::Status(503),
            }
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_wikipedia_error_answer_is_an_unreadable_fallback() {
    let server = FakeServer::start(|request| {
        if to_wikipedia(request) {
            Response::html(r#"{"error":{"code":"badvalue","info":"Unrecognized value"}}"#)
                .typed("application/json")
        } else {
            Response::status(202).typed("text/html")
        }
    })
    .await;
    let error = engine(&server)
        .search("rust", Lang::Fr)
        .await
        .expect_err("no engine answers");
    assert!(
        matches!(
            error,
            Error::Unavailable {
                fallback: SearchFailure::Unreadable,
                ..
            }
        ),
        "{error}"
    );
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
    let fallback = Url::parse(&server.url("/w/api.php")).expect("the fake address");
    config.set_fallback_endpoint(fallback);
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
async fn a_search_without_results_is_not_a_failure() {
    let empty = r#"<html><body><div class="no-results">No results.</div></body></html>"#;
    let server = FakeServer::start(move |_request| Response::html(empty)).await;
    let report = engine(&server)
        .search("nothing at all", Lang::Fr)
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

#[tokio::test]
async fn search_uses_the_accept_language_and_wikipedia_of_the_requested_language() {
    let server = FakeServer::start(|request| {
        if request.path.starts_with("/w/") {
            Response::html(WIKIPEDIA).typed("application/json; charset=utf-8")
        } else {
            Response::status(202).typed("text/html")
        }
    })
    .await;
    let engine = engine_with(&server, |config| {
        config.fallback_endpoint_fr = Url::parse(&server.url("/w/fr/api.php")).expect("fr");
        config.fallback_endpoint_en = Url::parse(&server.url("/w/en/api.php")).expect("en");
    });

    engine
        .search("keyboard", Lang::En)
        .await
        .expect("english fallback answers");
    engine
        .search("clavier", Lang::Fr)
        .await
        .expect("french fallback answers");

    let requests = server.requests();
    assert_eq!(
        requests[0]
            .headers
            .get("accept-language")
            .map(String::as_str),
        Some("en-US,en;q=0.9")
    );
    assert!(requests[2].path.starts_with("/w/en/api.php?"));
    assert_eq!(
        requests[3]
            .headers
            .get("accept-language")
            .map(String::as_str),
        Some("fr-FR,fr;q=0.9,en;q=0.8")
    );
    assert!(requests[5].path.starts_with("/w/fr/api.php?"));
}
