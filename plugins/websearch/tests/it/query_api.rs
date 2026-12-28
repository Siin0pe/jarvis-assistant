//! `websearch.query_api`: a public JSON API asked for a few fields. Every
//! test uses a local fake server, never the network.

#![expect(clippy::expect_used, reason = "test helpers outside #[test] functions")]

use crate::support::http::{FakeServer, Response};

use jarvis_websearch::{ApiAnswer, Config, Error, MAX_ANSWER_BYTES, WebSearch};

const PRICE: &str = r#"{"bitcoin":{"eur":43832,"eur_24h_change":5.0},"tags":["a","b"]}"#;

fn json(body: &str) -> Response {
    Response::html(body).typed("application/json")
}

async fn ask(answer: Response, fields: &[&str], max_bytes: usize) -> Result<ApiAnswer, Error> {
    let server = FakeServer::start(move |_| answer.clone()).await;
    let mut config = Config::duckduckgo()
        .expect("the default configuration")
        .with_private_addresses_for_tests();
    config.max_page_bytes = max_bytes;
    let fields: Vec<String> = fields.iter().map(|&field| field.to_owned()).collect();
    WebSearch::new(config)
        .expect("the client builds")
        .query_api(&server.url("/price?ids=bitcoin"), &fields)
        .await
}

#[tokio::test]
async fn a_short_answer_comes_whole_with_its_address() {
    let answer = ask(json(PRICE), &[], 1_000).await.expect("an answer");
    assert_eq!(answer.text, PRICE);
    assert!(!answer.truncated);
    assert!(answer.url.ends_with("/price?ids=bitcoin"), "{answer:?}");
}

#[tokio::test]
async fn only_the_fields_asked_come_back() {
    let answer = ask(json(PRICE), &["/bitcoin/eur", "/tags/1"], 1_000)
        .await
        .expect("an answer");
    assert_eq!(answer.text, "/bitcoin/eur = 43832\n/tags/1 = \"b\"");
}

#[tokio::test]
async fn a_wrong_field_gives_the_whole_answer_to_read_the_right_one() {
    let answer = ask(json(PRICE), &["/bitcoin/eur", "/bitcoin/usd"], 1_000)
        .await
        .expect("an answer");
    assert_eq!(answer.text, PRICE);
    assert_eq!(answer.missing, ["/bitcoin/usd"]);
}

/// The dates are past ones, so that neither is « today » or « tomorrow ».
#[tokio::test]
async fn a_field_is_read_in_the_answer_as_the_model_sees_it() {
    let forecast = r#"{"daily":{"rain":[0.0,5.7],"time":["2020-01-03","2020-01-04"]}}"#;
    let answer = ask(json(forecast), &["/daily/1/rain", "/daily/1/time"], 1_000)
        .await
        .expect("an answer");
    assert_eq!(
        answer.text,
        "/daily/1/rain = 5.7\n/daily/1/time = \"2020-01-04 (Saturday)\""
    );
    assert_eq!(answer.missing, Vec::<String>::new());
}

#[tokio::test]
async fn a_long_answer_is_cut_and_says_so() {
    let long = format!("[{}1]", "1,".repeat(MAX_ANSWER_BYTES));
    let answer = ask(json(&long), &[], 100_000).await.expect("an answer");
    assert!(answer.truncated);
    assert_eq!(answer.text.len(), MAX_ANSWER_BYTES);
}

#[tokio::test]
async fn an_answer_that_gives_no_figure_is_an_error() {
    let page = ask(Response::html("<html></html>"), &["/a"], 1_000).await;
    assert!(matches!(page, Err(Error::NotJson(_))), "{page:?}");
    let busy = ask(Response::status(429), &["/a"], 1_000).await;
    assert!(matches!(busy, Err(Error::Status(429))), "{busy:?}");
    let long = ask(json(PRICE), &["/a"], 10).await;
    assert!(matches!(long, Err(Error::AnswerTooLong)), "{long:?}");
}

#[tokio::test]
async fn an_address_on_this_machine_is_refused_before_any_request() {
    let server = FakeServer::start(|_| json(PRICE)).await;
    let engine = WebSearch::new(Config::duckduckgo().expect("the configuration"))
        .expect("the client builds");
    let refused = engine
        .query_api(&server.url("/"), &["/bitcoin".to_owned()])
        .await;
    assert!(matches!(refused, Err(Error::PrivateAddress)), "{refused:?}");
    assert_eq!(server.requests(), []);
}
