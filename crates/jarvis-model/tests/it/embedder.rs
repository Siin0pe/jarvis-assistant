//! [`LocalEmbedder`] over a fake llama-server: when its server starts, what
//! it gives while there is none, and what it asks for.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use jarvis_model::{LlamaServerConfig, LocalEmbedder};
use jarvis_protocol::TextEmbedder;

use crate::support::fake_server::{Answer, FakeLauncher};
use crate::support::setup::timings;

const MODEL: &str = "fake-embedding";
const FILE: &str = "embedding.gguf";

#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
fn embedder(models: &Path, fake: &FakeLauncher) -> LocalEmbedder {
    let mut config = LlamaServerConfig::new("llama-server.exe", models);
    config.timings = timings();
    LocalEmbedder::new(config, Arc::new(fake.clone()), MODEL, FILE).unwrap()
}

#[expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]
fn install(models: &Path) {
    std::fs::create_dir_all(models.join(MODEL)).unwrap();
    std::fs::write(models.join(MODEL).join(FILE), b"").unwrap();
}

/// Asks until the server answers.
#[expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
async fn meanings(embedder: &LocalEmbedder, texts: &[String]) -> usize {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(meanings) = embedder.embed(texts).await {
                return meanings.len();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the server never answered")
}

#[tokio::test]
async fn a_model_installed_while_jarvis_runs_starts_its_server_once() {
    let models = tempfile::tempdir().unwrap();
    let fake = FakeLauncher::new();
    fake.state().answer = Answer::Embeddings;
    let embedder = embedder(models.path(), &fake);
    let texts = ["un".to_owned(), "deux".to_owned()];

    embedder.switch(true);
    assert_eq!(embedder.embed(&texts).await, None);
    assert_eq!(fake.launches(), 0, "no model, no server");

    install(models.path());
    assert_eq!(embedder.embed(&texts).await, None, "it only starts");
    assert_eq!(meanings(&embedder, &texts).await, 2);
    assert_eq!(fake.launches(), 1);

    let args: Vec<String> = fake.state().launches[0]
        .args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert!(args.contains(&"--embeddings".to_owned()), "{args:?}");
    // The graphics card stays to the language model.
    assert!(
        args.windows(2).any(|pair| pair == ["--device", "none"]),
        "{args:?}"
    );
    embedder.close().await.unwrap();
}

#[tokio::test]
async fn a_server_that_refuses_or_gives_another_number_of_texts_gives_nothing() {
    let models = tempfile::tempdir().unwrap();
    install(models.path());
    let fake = FakeLauncher::new();
    fake.state().answer = Answer::Embeddings;
    let embedder = embedder(models.path(), &fake);
    embedder.switch(true);
    let two = ["un".to_owned(), "deux".to_owned()];
    assert_eq!(meanings(&embedder, &two).await, 2);

    // The fake always gives two.
    assert_eq!(embedder.embed(&two[..1]).await, None);
    fake.state().answer = Answer::Ok;
    assert_eq!(embedder.embed(&two).await, None, "`{{}}` is no answer");
    embedder.close().await.unwrap();
}

#[tokio::test]
async fn a_frozen_server_does_not_hold_the_turn_and_starts_again() {
    let models = tempfile::tempdir().unwrap();
    install(models.path());
    let fake = FakeLauncher::new();
    fake.state().answer = Answer::Embeddings;
    let embedder = embedder(models.path(), &fake);
    embedder.switch(true);
    let two = ["un".to_owned(), "deux".to_owned()];
    meanings(&embedder, &two).await;

    fake.state().answer = Answer::Mute;
    let asked = tokio::time::timeout(Duration::from_secs(5), embedder.embed(&two)).await;
    assert_eq!(asked.expect("the turn waited"), None);
    fake.state().answer = Answer::Embeddings;
    assert_eq!(meanings(&embedder, &two).await, 2);
    assert_eq!(fake.launches(), 2);
    embedder.close().await.unwrap();
}

#[tokio::test]
async fn a_server_given_up_starts_again_at_a_request_after_a_while() {
    let models = tempfile::tempdir().unwrap();
    install(models.path());
    let fake = FakeLauncher::new();
    fake.state().answer = Answer::Embeddings;
    fake.state().fail_launch = true;
    let mut config = LlamaServerConfig::new("llama-server.exe", models.path());
    config.timings = timings();
    config.timings.stable_after = Duration::from_millis(500);
    let embedder = LocalEmbedder::new(config, Arc::new(fake.clone()), MODEL, FILE).unwrap();
    let two = ["un".to_owned(), "deux".to_owned()];
    embedder.switch(true);
    tokio::time::sleep(Duration::from_millis(100)).await;

    fake.state().fail_launch = false;
    let launches = fake.launches();
    assert_eq!(embedder.embed(&two).await, None);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(fake.launches(), launches, "not at every request");
    assert_eq!(meanings(&embedder, &two).await, 2);
    embedder.close().await.unwrap();
}

#[tokio::test]
async fn nothing_starts_after_the_close() {
    let models = tempfile::tempdir().unwrap();
    install(models.path());
    let fake = FakeLauncher::new();
    let embedder = embedder(models.path(), &fake);
    embedder.close().await.unwrap();
    embedder.switch(true);
    assert_eq!(embedder.embed(&["un".to_owned()]).await, None);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(fake.launches(), 0);
}

#[tokio::test]
async fn switched_off_its_server_stops_until_it_is_switched_on_again() {
    let models = tempfile::tempdir().unwrap();
    install(models.path());
    let fake = FakeLauncher::new();
    fake.state().answer = Answer::Embeddings;
    let embedder = embedder(models.path(), &fake);
    let two = ["un".to_owned(), "deux".to_owned()];
    assert_eq!(embedder.embed(&two).await, None);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(fake.launches(), 0, "off until it is switched on");

    embedder.switch(true);
    meanings(&embedder, &two).await;
    embedder.switch(false);
    tokio::time::timeout(Duration::from_secs(10), async {
        while embedder.embed(&two).await.is_some() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the server never stopped");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(embedder.embed(&two).await, None);
    assert_eq!(fake.launches(), 1, "a request does not start it again");

    // The last of quick changes wins.
    embedder.switch(true);
    embedder.switch(false);
    embedder.switch(true);
    assert_eq!(meanings(&embedder, &two).await, 2);
    embedder.close().await.unwrap();
}
