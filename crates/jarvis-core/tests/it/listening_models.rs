//! The listening models installed after the voice started
//! (ADR-0080): when the last of them goes from downloading to ready, the
//! installer tells the voice once, so Jarvis hears his name without a
//! restart; models already installed, or only some of them, tell nothing.
//! The voice opens once every listening model and voice is installed. With a
//! store that installs at once.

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
        size: jarvis_protocol::Bytes::new(1_000),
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

/// Waits up to `patience` for `installer`'s voice models.
async fn voice_opens(installer: &ModelInstaller, patience: Duration) -> bool {
    tokio::time::timeout(patience, installer.voice_installed())
        .await
        .is_ok()
}

#[tokio::test]
async fn no_listed_model_does_not_open_the_voice() {
    // Before the journey's folder step is left, the installer lists no model
    // (ADR-0129): the voice waits instead of opening with nothing.
    let installer = ModelInstaller::new(
        EventBus::new(),
        Arc::new(InstantStore {
            needed: Vec::new(),
            failing: &[],
        }),
    );
    installer.start().await;

    assert!(!voice_opens(&installer, Duration::from_millis(50)).await);
}

#[tokio::test]
async fn the_voice_opens_once_its_models_are_installed_whatever_the_language_model() {
    // A first launch opens the voice for the journey's voice test and its
    // microphone step, while the language model still downloads or failed.
    let installer = ModelInstaller::new(
        EventBus::new(),
        Arc::new(InstantStore {
            needed: vec![
                needed("silero", ModelPart::Listening, false),
                needed("voice", ModelPart::Voice, false),
                needed("language", ModelPart::Language, false),
            ],
            failing: &["language"],
        }),
    );
    assert!(!voice_opens(&installer, Duration::from_millis(20)).await);

    installer.start().await;

    assert!(voice_opens(&installer, Duration::from_secs(5)).await);
}

#[tokio::test]
async fn a_voice_model_that_failed_keeps_the_voice_closed() {
    let installer = ModelInstaller::new(
        EventBus::new(),
        Arc::new(InstantStore {
            needed: vec![
                needed("silero", ModelPart::Listening, true),
                needed("voice", ModelPart::Voice, false),
            ],
            failing: &["voice"],
        }),
    );
    installer.start().await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while installer.state().phase != InstallPhase::Failed {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the installation did not end");

    assert!(!voice_opens(&installer, Duration::from_millis(50)).await);
}
