//! The models the application installs itself (JAR-37), behind the core's
//! [`ModelStore`] port: those of the manifest with an `app` part, in the
//! models folder (`<data>/models/`).

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{InstallOutcome, InstallProgress, ModelStore, ModelStoreError, NeededModel};
use tokio_util::sync::CancellationToken;

use crate::error::ModelsError;
use crate::install::{Installer, Outcome, Timeouts};
use crate::installed::installed;
use crate::manifest::Manifest;

/// The models folder, for the models of `manifest` the application needs.
#[derive(Debug, Clone)]
pub struct ModelsFolder {
    manifest: Arc<Manifest>,
    dest: PathBuf,
    timeouts: Timeouts,
}

impl ModelsFolder {
    /// The models of `manifest` that have an `app` part, in `dest`,
    /// downloaded with the default [`Timeouts`] (30 s to connect, 60 s
    /// without a byte, JAR-82).
    #[must_use]
    pub fn new(manifest: Manifest, dest: impl Into<PathBuf>) -> Self {
        Self {
            manifest: Arc::new(manifest),
            dest: dest.into(),
            timeouts: Timeouts::default(),
        }
    }

    /// The same, downloads waiting as long as `timeouts` says.
    #[must_use]
    pub fn with_timeouts(self, timeouts: Timeouts) -> Self {
        Self { timeouts, ..self }
    }
}

fn store_error(error: &ModelsError) -> ModelStoreError {
    ModelStoreError {
        reason: error.to_string(),
    }
}

fn join_error(error: &tokio::task::JoinError) -> ModelStoreError {
    ModelStoreError {
        reason: format!("the models folder could not be read: {error}"),
    }
}

#[async_trait]
impl ModelStore for ModelsFolder {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        let (manifest, dest) = (Arc::clone(&self.manifest), self.dest.clone());
        tokio::task::spawn_blocking(move || {
            manifest
                .needed()
                .map(|(model, part)| {
                    Ok(NeededModel {
                        model_id: model.id.clone(),
                        part,
                        lang: model.voice.as_ref().map(|voice| voice.lang),
                        size: model.files.iter().map(|file| file.size).sum(),
                        installed: installed(&dest, model).map_err(|err| store_error(&err))?,
                    })
                })
                .collect()
        })
        .await
        .map_err(|err| join_error(&err))?
    }

    async fn install(
        &self,
        model_id: &str,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        let model = match self.manifest.model(model_id) {
            Ok(model) if model.app.is_some() => model,
            // Only what the application needs: never a bench's model.
            Ok(_) | Err(_) => {
                return Err(store_error(&ModelsError::UnknownModel(model_id.to_owned())));
            }
        };
        let (dest, timeouts) = (self.dest.clone(), self.timeouts);
        // Opened for this model only: the folder's lock is held while it
        // downloads, never while Jarvis waits, so the `jarvis-models` tool
        // can run between two installs.
        let installer = tokio::task::spawn_blocking(move || Installer::open_with(dest, timeouts))
            .await
            .map_err(|err| join_error(&err))?
            .map_err(|err| store_error(&err))?;
        match installer.install_watched(model, progress, &cancel).await {
            Ok(Outcome::Stopped) => Ok(InstallOutcome::Stopped),
            Ok(Outcome::Installed | Outcome::AlreadyPresent) => Ok(InstallOutcome::Installed),
            Err(err) => Err(store_error(&err)),
        }
    }
}
