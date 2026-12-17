//! Against a real llama-server and model. Ignored by default: run with
//!
//! ```text
//! $env:JARVIS_LLAMA_SERVER = "C:\path\to\llama-server.exe"
//! $env:JARVIS_TEST_MODEL = "C:\path\to\model.gguf"
//! cargo nextest run -p jarvis-model --test real_server --run-ignored only --no-capture
//! ```
//!
//! nextest kills a test after 30 s, but a start may take up to 120 s
//! (ADR-0013; the spec's 60 s cold start is a target), so
//! `.config/nextest.toml` gives this test binary 150 s: the 120 s start plus
//! 30 s for the rest. `cargo test` (`-- --ignored --nocapture`) has no limit.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use std::path::PathBuf;
use std::time::Instant;

use jarvis_model::{LlamaClient, LlamaServerConfig, LlamaServerManager};
use jarvis_protocol::{
    ChatEvent, ChatMessage, ChatRequest, ModelHealth, ModelProfile, ModelProfileId, ModelServer,
    ProfileKind, ToolContent,
};
use reqwest::StatusCode;

fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("set {name}")))
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[tokio::test]
#[ignore = "needs llama-server and a GGUF model: set JARVIS_LLAMA_SERVER and JARVIS_TEST_MODEL"]
async fn starts_a_real_llama_server_behind_its_key() {
    let binary = env_path("JARVIS_LLAMA_SERVER");
    let model = env_path("JARVIS_TEST_MODEL");
    let models_dir = model.parent().unwrap().to_owned();
    let file = model.file_name().unwrap().to_string_lossy().into_owned();

    let manager = LlamaServerManager::new(LlamaServerConfig::new(binary, models_dir)).unwrap();
    let profile = ModelProfile {
        name: ModelProfileId::new("test"),
        kind: ProfileKind::Standard,
        base_url: format!("http://127.0.0.1:{}", free_port()),
        model: file,
        mmproj: None,
        model_id: None,
        mmproj_id: None,
        model_path: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    };

    let started = Instant::now();
    manager.start(&profile).await.unwrap();
    println!(
        "cold start: {:.1} s (spec target: under 60 s)",
        started.elapsed().as_secs_f64()
    );
    assert_eq!(manager.health().await, ModelHealth::Ready);

    let endpoint = manager.endpoint().await.unwrap();
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let models = format!("{}/v1/models", endpoint.base_url);

    let without_key = client.get(&models).send().await.unwrap();
    assert_eq!(without_key.status(), StatusCode::UNAUTHORIZED);
    let with_key = client
        .get(&models)
        .bearer_auth(endpoint.api_key.clone().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(with_key.status(), StatusCode::OK);

    // One streamed answer, thinking off.
    let chat = LlamaClient::new().unwrap();
    let request = ChatRequest {
        model: "test".into(),
        messages: vec![ChatMessage::User(vec![ToolContent::Text {
            text: "Reply with the single word OK.".into(),
        }])],
        tools: Vec::new(),
        thinking: jarvis_protocol::Thinking::Off,
    };
    let mut stream = chat.chat(&endpoint, &request).await.unwrap();
    let mut answer = String::new();
    let mut finished = false;
    while let Some(event) = stream.next().await.unwrap() {
        match event {
            ChatEvent::Text(text) => answer.push_str(&text),
            ChatEvent::Reasoning(_) | ChatEvent::Speed(_) => {}
            ChatEvent::Finished(finish) => {
                println!("answer: {answer:?}, finish: {finish:?}");
                finished = true;
            }
        }
    }
    assert!(finished);
    assert_ne!(answer, "");

    manager.stop().await.unwrap();
    assert_eq!(manager.health().await, ModelHealth::Stopped);
}
