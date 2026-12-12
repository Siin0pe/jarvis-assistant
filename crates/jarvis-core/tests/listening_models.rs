//! The listening models installed after the voice started (JAR-91,
//! ADR-0080): when the last of them goes from downloading to ready, the
//! installer tells the voice once, so Jarvis hears his name without a
//! restart; models already installed, or only some of them, tell nothing.
//! With a store that installs at once.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{EventBus, ListeningReady, ModelInstaller};
use jarvis_protocol::{
    InstallOutcome, InstallPhase, InstallProgress, ModelFailure, ModelPart, ModelStore,
    ModelStoreError, NeededModel,
};
use tokio_util::sync::CancellationToken;

/// A store that installs each model as soon as it is asked, except the
/// ones it is told fail.
struct InstantStore {
    needed: Vec<NeededModel>,
    failing: &'static [&'static str],
}

#[async_trait]
impl ModelStore for InstantStore {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        Ok(self.needed.clone())
    }

    async fn install(
        &self,
        model_id: &str,
        _progress: &(dyn Fn(InstallProgress) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        if self.failing.contains(&model_id) {
            return Err(ModelStoreError {
                failure: ModelFailure::Server,
                reason: "the fake store fails it".to_owned(),
            });
        }
        Ok(InstallOutcome::Installed)
    }
}

/// Counts what the voice is told.
#[derive(Default)]
struct Voice(AtomicUsize);

impl ListeningReady for Voice {
    fn ready(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn needed(id: &str, part: ModelPart, installed: bool) -> NeededModel {
    NeededModel {
        model_id: id.to_owned(),
        part,
        lang: None,
        size: 1_000,
        installed,
    }
}

/// Installs `models` to the end and returns how many times the voice was
/// told.
async fn told(models: Vec<NeededModel>, failing: &'static [&'static str]) -> usize {
    let installer = ModelInstaller::new(
        EventBus::new(),
        Arc::new(InstantStore {
            needed: models,
            failing,
        }),
    );
    let voice = Arc::new(Voice::default());
    installer.on_listening_ready(Arc::clone(&voice) as Arc<dyn ListeningReady>);
    installer.start().await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while !matches!(
            installer.state().phase,
            InstallPhase::Ready | InstallPhase::Failed
        ) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the installation did not end");
    voice.0.load(Ordering::SeqCst)
}

#[tokio::test]
async fn the_voice_is_told_once_when_the_last_listening_model_is_installed() {
    let models = vec![
        needed("silero", ModelPart::Listening, false),
        needed("voice", ModelPart::Voice, false),
        needed("nemotron", ModelPart::Listening, false),
        needed("language", ModelPart::Language, false),
    ];
    assert_eq!(told(models, &[]).await, 1);
}

#[tokio::test]
async fn listening_models_already_installed_tell_the_voice_nothing() {
    let models = vec![
        needed("silero", ModelPart::Listening, true),
        needed("nemotron", ModelPart::Listening, true),
        needed("language", ModelPart::Language, false),
    ];
    assert_eq!(told(models, &[]).await, 0);
}

#[tokio::test]
async fn a_listening_model_that_failed_tells_the_voice_nothing() {
    let models = vec![
        needed("silero", ModelPart::Listening, false),
        needed("nemotron", ModelPart::Listening, false),
    ];
    assert_eq!(told(models, &["nemotron"]).await, 0);
}

#[tokio::test]
async fn the_last_listening_model_installed_alone_tells_the_voice() {
    let models = vec![
        needed("silero", ModelPart::Listening, true),
        needed("nemotron", ModelPart::Listening, false),
    ];
    assert_eq!(told(models, &[]).await, 1);
}
