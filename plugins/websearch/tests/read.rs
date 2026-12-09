//! `websearch.read`: fetch a page, clean it to its article text, and name
//! the address it finally came from (JAR-24). Every test uses a local fake
//! server, never the network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]
#![allow(
    dead_code,
    reason = "each test file uses a different part of the fake server"
)]

#[path = "support/http.rs"]
mod http;

use http::{FakeServer, Response};
use jarvis_websearch::{Config, Error, WebSearch};
use url::Url;

/// An article surrounded by what a reader must not keep.
const ARTICLE: &str = r#"<!DOCTYPE html>
<html><head>
  <title>Le titre de la page</title>
  <meta property="og:site_name" content="Exemple">
</head><body>
  <nav>Menu principal</nav>
  <script>alert('ce script ne se lit pas')</script>
  <article>
    <h1>Les délais de connexion</h1>
    <p>Premier paragraphe, avec du texte utile et une idée claire.</p>
    <p>Second paragraphe, plus long, qui explique la suite en plusieurs mots.</p>
  </article>
  <footer>Pied de page</footer>
</body></html>"#;

/// An engine whose client may reach the fake server on loopback.
fn engine(server: &FakeServer, adjust: impl FnOnce(&mut Config)) -> WebSearch {
    let mut config = Config::duckduckgo()
        .expect("the default configuration")
        .with_private_addresses_for_tests();
    config.search_endpoint = Url::parse(&server.url("/html/")).expect("the fake address");
    adjust(&mut config);
    WebSearch::new(config).expect("the client builds")
}

#[tokio::test]
async fn a_page_is_cleaned_and_named_by_its_final_address() {
    let server = FakeServer::start(|request| match request.path.as_str() {
        "/start" => Response::status(302).redirect("/article"),
        _ => Response::html(ARTICLE),
    })
    .await;
    let page = engine(&server, |_| {})
        .read(&server.url("/start"))
        .await
        .expect("the page is read");

    assert_eq!(page.url, server.url("/article"));
    assert!(
        page.title.contains("délais") || page.title.contains("titre"),
        "{page:?}"
    );
    assert_eq!(page.site, "Exemple");
    assert!(page.text.contains("Les délais de connexion"), "{page:?}");
    assert!(
        page.text.contains("Premier paragraphe"),
        "the article text is kept: {page:?}"
    );
    assert!(!page.text.contains("Menu principal"), "{page:?}");
    assert!(!page.text.contains("ce script"), "{page:?}");
    assert!(!page.text.contains("Pied de page"), "{page:?}");
    assert!(!page.truncated, "{page:?}");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn a_plain_text_page_is_kept_as_it_is() {
    let server = FakeServer::start(|_request| {
        Response::status(200)
            .typed("text/plain; charset=utf-8")
            .with_body("Bonjour.\n\nDeuxième paragraphe.")
    })
    .await;
    let page = engine(&server, |_| {})
        .read(&server.url("/notes.txt"))
        .await
        .expect("the page is read");
    assert!(page.text.contains("Bonjour."), "{page:?}");
    assert!(page.text.contains("Deuxième paragraphe."), "{page:?}");
    assert!(!page.text.contains("Pied de page"), "{page:?}");
}

#[tokio::test]
async fn a_page_past_the_download_limit_is_cut_and_says_so() {
    let long = format!(
        "<html><body><article><p>{}</p></article></body></html>",
        "a".repeat(8_000)
    );
    let server = FakeServer::start(move |_request| Response::html(long.clone())).await;
    let page = engine(&server, |config| config.max_page_bytes = 512)
        .read(&server.url("/long"))
        .await
        .expect("the page is read as far as the limit");
    assert!(page.truncated, "{page:?}");
    assert!(page.text.chars().count() <= 512, "{page:?}");
}

#[tokio::test]
async fn the_cleaned_text_is_cut_at_the_text_limit() {
    let long = format!(
        "<html><body><article><p>{}</p></article></body></html>",
        "mot ".repeat(2_000)
    );
    let server = FakeServer::start(move |_request| Response::html(long.clone())).await;
    let page = engine(&server, |config| config.max_text_bytes = 200)
        .read(&server.url("/long"))
        .await
        .expect("the page is read");
    assert!(page.truncated, "{page:?}");
    assert!(page.text.len() <= 200, "{page:?}");
}

#[tokio::test]
async fn a_page_that_is_not_html_is_refused() {
    let server = FakeServer::start(|_request| {
        Response::status(200)
            .typed("application/pdf")
            .with_body("%PDF-1.7")
    })
    .await;
    let error = engine(&server, |_| {})
        .read(&server.url("/document.pdf"))
        .await
        .expect_err("a PDF is not a page this tool reads");
    assert!(
        matches!(&error, Error::UnsupportedContent(kind) if kind == "application/pdf"),
        "{error}"
    );
}

#[tokio::test]
async fn a_page_with_nothing_to_read_is_an_error() {
    let server = FakeServer::start(|_request| {
        Response::html("<html><body><script>only()</script></body></html>")
    })
    .await;
    let error = engine(&server, |_| {})
        .read(&server.url("/empty"))
        .await
        .expect_err("nothing can be read");
    assert!(matches!(error, Error::NoText), "{error}");
}

#[tokio::test]
async fn an_address_of_the_machine_or_a_private_network_is_refused() {
    let server = FakeServer::start(|_request| Response::html(ARTICLE)).await;
    let websearch = engine(&server, |config| {
        config.allow_private_addresses = false;
    });
    for address in [
        server.url("/article"),
        "http://localhost/".to_owned(),
        "http://[::1]/".to_owned(),
        "http://10.1.2.3/".to_owned(),
        "http://172.16.0.1/".to_owned(),
        "http://192.168.0.1/".to_owned(),
        "http://169.254.169.254/latest/meta-data".to_owned(),
    ] {
        let error = websearch
            .read(&address)
            .await
            .expect_err("a private address is refused");
        assert!(matches!(error, Error::PrivateAddress), "{address}: {error}");
    }
    assert_eq!(server.requests(), Vec::new());
}

#[tokio::test]
async fn only_http_addresses_are_read() {
    let server = FakeServer::start(|_request| Response::html(ARTICLE)).await;
    let websearch = engine(&server, |_| {});
    for address in [
        "file:///etc/passwd",
        "ftp://example.org/a",
        "data:text/html,x",
    ] {
        let error = websearch
            .read(address)
            .await
            .expect_err("the scheme is refused");
        assert!(
            matches!(error, Error::UnsupportedScheme),
            "{address}: {error}"
        );
    }
    let error = websearch
        .read("not an address")
        .await
        .expect_err("the address does not parse");
    assert!(matches!(error, Error::BadUrl(_)), "{error}");
    assert_eq!(server.requests(), Vec::new());
}

#[tokio::test]
async fn a_server_error_is_reported() {
    let server = FakeServer::start(|_request| Response::status(404)).await;
    let error = engine(&server, |_| {})
        .read(&server.url("/missing"))
        .await
        .expect_err("a 404 is a failure");
    assert!(matches!(error, Error::Status(404)), "{error}");
}
