//! `LlamaClient`'s other outcomes: a status message that is not JSON, a
//! request that carries no key, and an endpoint nobody listens on.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fake_http.rs"]
mod fake_http;

use fake_http::{collect, finish, request, serve, sse};
use jarvis_model::LlamaClient;
use jarvis_protocol::{ChatError, ModelEndpoint};

#[tokio::test]
async fn a_status_message_that_is_not_json_is_the_body() {
    let (endpoint, _) = serve(
        "500 Internal Server Error",
        "the model ran out of memory".into(),
        64,
    )
    .await;
    assert_eq!(
        collect(&endpoint, &request()).await.unwrap_err(),
        ChatError::Status {
            status: 500,
            message: "the model ran out of memory".into(),
        }
    );
}

#[tokio::test]
async fn an_endpoint_without_a_key_sends_no_authorization_header() {
    let (mut endpoint, received) = serve("200 OK", sse(&[finish("stop")], true), 64).await;
    endpoint.api_key = None;
    collect(&endpoint, &request()).await.unwrap();
    let head = received.await.unwrap().head.to_ascii_lowercase();
    assert!(!head.contains("authorization"), "{head}");
}

#[tokio::test]
async fn an_endpoint_nobody_listens_on_is_a_connection_error() {
    // A free port, closed at once: nothing listens there when the request
    // goes out.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let endpoint = ModelEndpoint {
        base_url: format!("http://127.0.0.1:{port}"),
        api_key: Some("k3y".into()),
    };
    let error = LlamaClient::new()
        .unwrap()
        .chat(&endpoint, &request())
        .await
        .unwrap_err();
    assert!(matches!(error, ChatError::Connection(_)), "{error}");
}
