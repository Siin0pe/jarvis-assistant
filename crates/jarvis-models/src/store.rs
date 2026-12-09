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
use crate::space::FreeSpace;

/// The models folder, for the models of `manifest` the application needs.
#[derive(Clone)]
pub struct ModelsFolder {
    manifest: Arc<Manifest>,
    dest: PathBuf,
    timeouts: Timeouts,
    /// The system's when `None` (JAR-253).
    free_space: Option<FreeSpace>,
}

impl std::fmt::Debug for ModelsFolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelsFolder")
            .field("dest", &self.dest)
            .finish_non_exhaustive()
    }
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
            free_space: None,
        }
    }

    /// The same, downloads waiting as long as `timeouts` says.
    #[must_use]
    pub fn with_timeouts(self, timeouts: Timeouts) -> Self {
        Self { timeouts, ..self }
    }

    /// The same, the disk's free space read through `free_space` instead of
    /// the system (a test with a full disk, JAR-253).
    #[must_use]
    pub fn with_free_space(self, free_space: FreeSpace) -> Self {
        Self {
            free_space: Some(free_space),
            ..self
        }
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
        let (dest, timeouts, free_space) =
            (self.dest.clone(), self.timeouts, self.free_space.clone());
        // Opened for this model only: the folder's lock is held while it
        // downloads, never while Jarvis waits, so the `jarvis-models` tool
        // can run between two installs.
        let installer = tokio::task::spawn_blocking(move || {
            let installer = Installer::open_with(dest, timeouts)?;
            Ok(match free_space {
                Some(free_space) => installer.with_free_space(free_space),
                None => installer,
            })
        })
        .await
        .map_err(|err| join_error(&err))?
        .map_err(|err: ModelsError| store_error(&err))?;
        match installer.install_watched(model, progress, &cancel).await {
            Ok(Outcome::Stopped) => Ok(InstallOutcome::Stopped),
            Ok(Outcome::Installed | Outcome::AlreadyPresent) => Ok(InstallOutcome::Installed),
            Err(err) => Err(store_error(&err)),
        }
    }
}
