//! [`LocalModel`] over the manager: what it does while the server is not
//! ready, how it passes the server's own refusal on, and the restart of a
//! server that stays silent on a request.

use crate::support::fake_http::request;
use crate::support::fake_server::Answer;
use crate::support::fake_server::FakeLauncher;
use crate::support::setup::{Setup, setup, timings, wait_for};

use std::sync::Arc;
use std::time::Duration;

use jarvis_model::LlamaServerManager;
use jarvis_model::{LlamaClient, LocalModel};
use jarvis_protocol::{ChatError, ChatEvent, ChatModel, ChatRequest, ModelHealth, ModelServer};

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
    let model = LocalModel::new(LlamaClient::new().unwrap(), Arc::new(s.manager), |_, _| {
        None
    });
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

    let model = LocalModel::new(LlamaClient::new().unwrap(), Arc::new(s.manager), |_, _| {
        None
    });
    assert_eq!(
        chat_error(&model, &request()).await,
        ChatError::Status {
            status: 500,
            message: "{}".into(),
        }
    );
}

/// The error of a server silent for the whole limit.
fn silent() -> ChatError {
    ChatError::Connection("the model server gave nothing for 600 s".into())
}

/// A ready server whose manager the model shares with the test.
struct Served {
    manager: Arc<LlamaServerManager>,
    fake: FakeLauncher,
    model: LocalModel,
    _models: tempfile::TempDir,
}

/// A server that answers `/health` and treats chat requests as `answer` says,
/// with no health check while the test runs: only the silence of a request
/// can restart it.
async fn served(answer: Answer) -> Served {
    let mut timings = timings();
    timings.health_interval = Duration::from_hours(1);
    let Setup {
        manager,
        fake,
        profile,
        _models: models,
    } = setup(timings);
    if let Err(error) = manager.start(&profile).await {
        panic!("the fake server did not start: {error}");
    }
    fake.state().answer = answer;
    let manager = Arc::new(manager);
    let server: Arc<dyn ModelServer> = manager.clone();
    let Ok(client) = LlamaClient::new() else {
        panic!("no http client");
    };
    Served {
        model: LocalModel::new(client, server, |_, _| None),
        manager,
        fake,
        _models: models,
    }
}

/// Waits until the chat request reached the server.
async fn wait_unanswered(fake: &FakeLauncher) {
    let reached = tokio::time::timeout(Duration::from_secs(5), async {
        while fake.state().unanswered == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "the request never reached the server");
}

/// The silent launch takes no request any more, and the next one, with
/// another key than `silent_key`, becomes ready.
async fn assert_relaunched(served: &Served, silent_key: Option<&str>) {
    // Asked before anything else runs: the next request must not find it.
    let next = served.manager.endpoint().await;
    assert!(
        next.is_none_or(|endpoint| endpoint.api_key.as_deref() != silent_key),
        "the silent server still takes requests"
    );
    let mut updates = served.manager.health_updates();
    wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;
    assert_eq!(served.fake.launches(), 2);
    assert_eq!(served.fake.state().kills, 1);
    let Some(endpoint) = served.manager.endpoint().await else {
        panic!("no endpoint once ready");
    };
    assert_ne!(endpoint.api_key.as_deref(), silent_key);
}

#[tokio::test]
async fn a_server_silent_before_its_answer_is_relaunched_though_health_answers() {
    let served = served(Answer::Mute).await;
    let silent_key = served.manager.endpoint().await.unwrap().api_key;
    let model = served.model.clone();
    let asked = tokio::spawn(async move { chat_error(&model, &request()).await });
    wait_unanswered(&served.fake).await;

    tokio::time::pause();
    let error = asked.await.unwrap();
    tokio::time::resume();

    assert_eq!(error, silent());
    assert_relaunched(&served, silent_key.as_deref()).await;
}

#[tokio::test]
async fn a_server_silent_in_the_middle_of_its_answer_is_relaunched() {
    let served = served(Answer::Stall).await;
    let silent_key = served.manager.endpoint().await.unwrap().api_key;
    let mut stream = served.model.chat(&request()).await.ok().unwrap();
    assert_eq!(stream.next().await, Ok(Some(ChatEvent::Text("Bon".into()))));

    tokio::time::pause();
    let error = stream.next().await.unwrap_err();
    tokio::time::resume();

    assert_eq!(error, silent());
    assert_relaunched(&served, silent_key.as_deref()).await;
}

#[tokio::test]
async fn an_error_the_server_answers_restarts_nothing() {
    let served = served(Answer::Broken).await;
    let error = chat_error(&served.model, &request()).await;
    assert!(matches!(error, ChatError::Status { .. }), "{error}");
    assert_eq!(served.manager.health().await, ModelHealth::Ready);
    assert_eq!(served.fake.launches(), 1);
}

#[tokio::test]
async fn a_late_report_of_a_silent_launch_leaves_the_next_one_alone() {
    let served = served(Answer::Ok).await;
    let first = served.manager.endpoint().await.unwrap();

    served.manager.restart_silent(&first);
    // Nothing ran in between: withdrawn at once, before the supervision task.
    assert_eq!(served.manager.endpoint().await, None);
    assert_eq!(served.manager.health().await, ModelHealth::Starting);
    assert_relaunched(&served, first.api_key.as_deref()).await;

    served.manager.restart_silent(&first);
    assert_eq!(served.manager.health().await, ModelHealth::Ready);
    assert_eq!(served.fake.launches(), 2);
}

#[tokio::test]
async fn silent_restarts_count_until_down() {
    let served = served(Answer::Ok).await;
    let mut updates = served.manager.health_updates();
    for _restart in 0..timings().max_restarts {
        let Some(endpoint) = served.manager.endpoint().await else {
            panic!("no endpoint once ready");
        };
        served.manager.restart_silent(&endpoint);
        wait_for(&mut updates, |h| *h == ModelHealth::Ready).await;
    }
    let Some(endpoint) = served.manager.endpoint().await else {
        panic!("no endpoint once ready");
    };

    served.manager.restart_silent(&endpoint);

    wait_for(&mut updates, |h| matches!(h, ModelHealth::Down { .. })).await;
    assert_eq!(served.fake.launches(), 4);
}

#[tokio::test]
async fn a_silent_server_that_cannot_be_killed_is_down() {
    let served = served(Answer::Ok).await;
    served.fake.state().kill_fails = true;
    let endpoint = served.manager.endpoint().await.unwrap();
    let mut updates = served.manager.health_updates();

    served.manager.restart_silent(&endpoint);

    wait_for(&mut updates, |h| matches!(h, ModelHealth::Down { .. })).await;
    assert_eq!(served.fake.launches(), 1);
}
