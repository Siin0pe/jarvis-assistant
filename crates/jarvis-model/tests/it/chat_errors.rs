//! `LlamaClient`'s other outcomes: a status message that is not JSON, a
//! request past the context, a request that carries no key, and an endpoint
//! nobody listens on or that takes a request and stays silent.

use std::time::Duration;

use crate::support::fake_http::{collect, finish, read_request, request, serve, sse};

use jarvis_model::LlamaClient;
use jarvis_protocol::{ChatError, ModelEndpoint};
use tokio::net::TcpListener;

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
async fn a_request_past_the_context_is_told_apart() {
    // llama-server's answer to a prompt longer than its context.
    let body = r#"{"error":{"code":400,"message":"request (44253 tokens) exceeds the available context size (32768 tokens), try increasing it","type":"exceed_context_size_error","n_prompt_tokens":44253,"n_ctx":32768}}"#;
    let (endpoint, _) = serve("400 Bad Request", body.into(), 64).await;
    assert_eq!(
        collect(&endpoint, &request()).await.unwrap_err(),
        ChatError::ContextFull(
            "request (44253 tokens) exceeds the available context size (32768 tokens), try increasing it"
                .into()
        )
    );
}

#[tokio::test]
async fn another_bad_request_keeps_its_status() {
    let body = r#"{"error":{"code":400,"message":"bad grammar","type":"invalid_request_error"}}"#;
    let (endpoint, _) = serve("400 Bad Request", body.into(), 64).await;
    assert_eq!(
        collect(&endpoint, &request()).await.unwrap_err(),
        ChatError::Status {
            status: 400,
            message: "bad grammar".into(),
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

// Paused time: the silence limit passes at once.
#[tokio::test(start_paused = true)]
async fn a_server_that_takes_the_request_and_says_nothing_ends_in_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_request(&mut stream).await;
        std::future::pending::<()>().await;
    });
    let endpoint = ModelEndpoint {
        base_url: format!("http://127.0.0.1:{port}"),
        api_key: None,
    };
    let error = tokio::time::timeout(Duration::from_secs(1200), collect(&endpoint, &request()))
        .await
        .expect("still waiting on a silent server")
        .unwrap_err();
    assert_eq!(
        error,
        ChatError::Connection("the model server gave nothing for 600 s".into())
    );
}
