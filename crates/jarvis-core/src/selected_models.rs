//! A model store that lists the language models the selection wants only
//! (ADR-0243): the catalogue holds one model per GPU
//! memory size, tens of gigabytes each, and the first start installs the
//! one the active profile names, once the journey lets it. Of the speech
//! recognition models, it lists the light one and the one chosen in the
//! settings (ADR-0244).

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    InstallOutcome, InstallProgress, ModelPart, ModelProfile, ModelStore, ModelStoreError,
    NeededModel, RecognitionModel,
};
use tokio_util::sync::CancellationToken;

/// Which language and vision models are wanted now, by `models.lock` id.
/// Read at each listing, so a profile that changes, or a journey that
/// moves on, changes what is installed.
pub trait LanguageSelection: Send + Sync {
    /// The ids wanted; none means no language model is installed now.
    fn wanted(&self) -> HashSet<String>;

    /// Whether the listening and voice models may be listed and downloaded
    /// now. `true` by default; the first-launch journey keeps them waiting
    /// until its folder step is left (ADR-0243).
    fn downloads_allowed(&self) -> bool {
        true
    }
}

/// A profile selects the two ids it names, always: a fixed selection.
impl LanguageSelection for ModelProfile {
    fn wanted(&self) -> HashSet<String> {
        let Some((model_id, mmproj_id)) = self.origin.catalogue_ids() else {
            return HashSet::new();
        };
        [Some(model_id), mmproj_id]
            .into_iter()
            .flatten()
            .map(str::to_owned)
            .collect()
    }
}

/// Which speech recognition model the settings in force choose. Read at each
/// listing, so a change of the setting changes what is installed.
pub trait RecognitionSelection: Send + Sync {
    /// The model chosen.
    fn recognition(&self) -> RecognitionModel;
}

/// A fixed choice.
impl RecognitionSelection for RecognitionModel {
    fn recognition(&self) -> RecognitionModel {
        *self
    }
}

/// `inner`, with the language models and vision projectors it lists cut
/// down to the ones `selection` wants, and the speech recognition models
/// to the light one and the one `recognition` chooses. Voices, the other
/// listening models and the tools' search pass untouched.
pub struct SelectedModels {
    inner: Arc<dyn ModelStore>,
    selection: Arc<dyn LanguageSelection>,
    recognition: Arc<dyn RecognitionSelection>,
}

impl SelectedModels {
    /// `inner` limited to what `selection` wants, with the light
    /// recognition model only. A profile with no id wants none: it reads a
    /// file put by hand.
    #[must_use]
    pub fn new(inner: Arc<dyn ModelStore>, selection: Arc<dyn LanguageSelection>) -> Self {
        Self {
            inner,
            selection,
            recognition: Arc::new(RecognitionModel::Light),
        }
    }

    /// The same, with the recognition model `recognition` chooses listed
    /// beside the light one.
    #[must_use]
    pub fn with_recognition(mut self, recognition: Arc<dyn RecognitionSelection>) -> Self {
        self.recognition = recognition;
        self
    }
}

/// Whether `model_id` is a speech recognition model other than the light
/// one and `chosen`'s: a download nobody asked for.
fn unchosen_recognizer(model_id: &str, chosen: RecognitionModel) -> bool {
    let kept = [RecognitionModel::Light.model_id(), chosen.model_id()];
    RecognitionModel::ALL
        .iter()
        .any(|model| model.model_id() == model_id)
        && !kept.contains(&model_id)
}

impl std::fmt::Debug for SelectedModels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectedModels")
            .field("wanted", &self.selection.wanted())
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl ModelStore for SelectedModels {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        let wanted = self.selection.wanted();
        let allowed = self.selection.downloads_allowed();
        let chosen = self.recognition.recognition();
        let mut needed = self.inner.needed().await?;
        needed.retain(|model| match model.part {
            ModelPart::Language | ModelPart::Vision => allowed && wanted.contains(&model.model_id),
            ModelPart::Listening => allowed && !unchosen_recognizer(&model.model_id, chosen),
            ModelPart::Voice | ModelPart::Tools => allowed,
        });
        Ok(needed)
    }

    async fn install(
        &self,
        model_id: &str,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        self.inner.install(model_id, progress, cancel).await
    }
}
