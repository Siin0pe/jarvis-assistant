//! The installation of the models as the core would report it (JAR-37):
//! the models Jarvis needs in `models.lock`, with their real sizes, for the
//! HUD's first start screen (JAR-158).

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use crate::model_install::{
    InstallOutcome, InstallPhase, InstallProgress, ModelFailure, ModelInstall, ModelItem,
    ModelItemStatus, ModelPart, ModelStore, ModelStoreError, NeededModel,
};
use crate::voice::Lang;

/// The models of `models.lock` that Jarvis needs, with their sizes: speech
/// detection, recognition, the wake word's two models, the two voices.
pub(crate) const NEEDED: [(&str, ModelPart, Option<Lang>, u64); 6] = [
    ("silero-vad-v6", ModelPart::Listening, None, 2_204_103),
    (
        "nemotron-3.5-asr-streaming-1120ms-int8",
        ModelPart::Listening,
        None,
        475_276_334,
    ),
    (
        "pocket-tts-fr-estelle",
        ModelPart::Voice,
        Some(Lang::Fr),
        226_846_855,
    ),
    (
        "pocket-tts-en-azelma",
        ModelPart::Voice,
        Some(Lang::En),
        226_452_256,
    ),
    (
        "jarvis-wakeword-features",
        ModelPart::Listening,
        None,
        2_434_196,
    ),
    ("jarvis-wakeword", ModelPart::Listening, None, 205_385),
];

/// The installation with every model in `status`, `done` bytes of each
/// (its size when ready).
#[must_use]
pub fn install(phase: InstallPhase, status: &[(ModelItemStatus, u64)]) -> ModelInstall {
    let items: Vec<ModelItem> = NEEDED
        .iter()
        .zip(status)
        .map(|(&(id, part, lang, size), (status, done))| ModelItem {
            model_id: id.to_owned(),
            part,
            lang,
            status: status.clone(),
            done_bytes: if *status == ModelItemStatus::Ready {
                size
            } else {
                (*done).min(size)
            },
            total_bytes: size,
        })
        .collect();
    ModelInstall::new(phase, items)
}

/// Every model installed: the state of a core that has started before.
#[must_use]
pub fn models_installed() -> ModelInstall {
    install(
        InstallPhase::Ready,
        &vec![(ModelItemStatus::Ready, 0); NEEDED.len()],
    )
}

/// A [`ModelStore`] whose models install at once: `needed` gives the list
/// it was made with, `install` reports each model's size and succeeds.
#[derive(Debug, Clone, Default)]
pub struct MockModelStore {
    needed: Vec<NeededModel>,
}

impl MockModelStore {
    /// A store where every model Jarvis needs is installed: nothing to do.
    #[must_use]
    pub fn installed() -> Self {
        Self::default()
    }

    /// A store that needs `models`.
    #[must_use]
    pub fn needing(models: Vec<NeededModel>) -> Self {
        Self { needed: models }
    }
}

#[async_trait]
impl ModelStore for MockModelStore {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        Ok(self.needed.clone())
    }

    async fn install(
        &self,
        model_id: &str,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        let model = self
            .needed
            .iter()
            .find(|model| model.model_id == model_id)
            .ok_or_else(|| ModelStoreError {
                failure: ModelFailure::Other,
                reason: format!("unknown model {model_id}"),
            })?;
        progress(InstallProgress {
            on_disk: model.size,
            received: model.size,
        });
        Ok(InstallOutcome::Installed)
    }
}
