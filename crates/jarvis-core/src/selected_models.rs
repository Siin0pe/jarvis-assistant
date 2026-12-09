//! A model store that lists the language models of the selected profile
//! only (JAR-253, ADR-0071): the catalogue holds one model per GPU memory
//! size, tens of gigabytes each, and the first start installs the one the
//! profile names, not all of them.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    InstallOutcome, InstallProgress, ModelPart, ModelProfile, ModelStore, ModelStoreError,
    NeededModel,
};
use tokio_util::sync::CancellationToken;

/// `inner`, with the language models and vision projectors it lists cut
/// down to the ones a profile names. Voices and the listening models pass
/// untouched.
pub struct SelectedModels {
    inner: Arc<dyn ModelStore>,
    wanted: HashSet<String>,
}

impl SelectedModels {
    /// `inner` limited to the `models.lock` ids that `profile` names. A
    /// profile with no id names none: it reads a file put by hand.
    #[must_use]
    pub fn new(inner: Arc<dyn ModelStore>, profile: &ModelProfile) -> Self {
        let wanted = [profile.model_id.as_ref(), profile.mmproj_id.as_ref()]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        Self { inner, wanted }
    }
}

impl std::fmt::Debug for SelectedModels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectedModels")
            .field("wanted", &self.wanted)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl ModelStore for SelectedModels {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        let mut needed = self.inner.needed().await?;
        needed.retain(|model| {
            !matches!(model.part, ModelPart::Language | ModelPart::Vision)
                || self.wanted.contains(&model.model_id)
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
