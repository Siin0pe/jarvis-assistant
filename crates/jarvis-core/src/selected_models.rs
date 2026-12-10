//! A model store that lists the language models the selection wants only
//! (JAR-253, ADR-0071; JAR-261): the catalogue holds one model per GPU
//! memory size, tens of gigabytes each, and the first start installs the
//! one the active profile names, once the journey lets it.

use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    InstallOutcome, InstallProgress, ModelPart, ModelProfile, ModelStore, ModelStoreError,
    NeededModel,
};
use tokio_util::sync::CancellationToken;

/// Which language and vision models are wanted now, by `models.lock` id.
/// Read at each listing, so a profile that changes, or a journey that
/// moves on, changes what is installed.
pub trait LanguageSelection: Send + Sync {
    /// The ids wanted; none means no language model is installed now.
    fn wanted(&self) -> HashSet<String>;
}

/// A profile selects the two ids it names, always: a fixed selection.
impl LanguageSelection for ModelProfile {
    fn wanted(&self) -> HashSet<String> {
        [self.model_id.as_ref(), self.mmproj_id.as_ref()]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }
}

/// `inner`, with the language models and vision projectors it lists cut
/// down to the ones `selection` wants. Voices and the listening models pass
/// untouched.
pub struct SelectedModels {
    inner: Arc<dyn ModelStore>,
    selection: Arc<dyn LanguageSelection>,
}

impl SelectedModels {
    /// `inner` limited to what `selection` wants. A profile with no id
    /// wants none: it reads a file put by hand.
    #[must_use]
    pub fn new(inner: Arc<dyn ModelStore>, selection: Arc<dyn LanguageSelection>) -> Self {
        Self { inner, selection }
    }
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
        let mut needed = self.inner.needed().await?;
        needed.retain(|model| {
            !matches!(model.part, ModelPart::Language | ModelPart::Vision)
                || wanted.contains(&model.model_id)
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
