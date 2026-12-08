//! [`LocalModel`] over the manager: what it does while the server is not
//! ready, and how it passes the server's own refusal on.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fake_http.rs"]
mod fake_http;
#[path = "support/fake_server.rs"]
mod fake_server;
#[path = "support/setup.rs"]
mod setup;

use std::sync::Arc;
use std::time::Duration;

use fake_http::request;
use fake_server::Answer;
use jarvis_model::{LlamaClient, LocalModel};
use jarvis_protocol::{ChatError, ChatModel, ChatRequest, ModelServer};
use setup::{setup, timings};

/// The error of one chat request. Its `Ok` side cannot be formatted, so
/// `unwrap_err` is no use here.
async fn chat_error(model: &LocalModel, request: &ChatRequest) -> ChatError {
    match model.chat(request).await {
        Ok(_stream) => panic!("the local model answered"),
        Err(error) => error,
    }
}

#[tokio::test]
async fn the_local_model_refuses_a_server_that_is_not_ready() {
    let s = setup(timings());
    let model = LocalModel::new(LlamaClient::new().unwrap(), Arc::new(s.manager));
    assert_eq!(
        chat_error(&model, &request()).await,
        ChatError::Connection("the model server is not ready".into())
    );
}

#[tokio::test]
async fn the_local_model_passes_the_server_status_through() {
    // No health check while the test runs: the monitor must not kill the
    // server it is about to ask.
    let mut timings = timings();
    timings.health_interval = Duration::from_secs(3600);
    let s = setup(timings);
    s.manager.start(&s.profile).await.unwrap();
    // Every request from now on, a chat one included, answers 500 `{}`.
    s.fake.state().answer = Answer::Broken;

    let model = LocalModel::new(LlamaClient::new().unwrap(), Arc::new(s.manager));
    assert_eq!(
        chat_error(&model, &request()).await,
        ChatError::Status {
            status: 500,
            message: "{}".into(),
        }
    );
}
