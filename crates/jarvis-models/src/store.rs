//! The models the application installs itself, behind the core's
//! [`ModelStore`] port: those of the manifest with an `app` part, in the
//! models folder (`<data>/models/` or the chosen one, ADR-0243).

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    InstallOutcome, InstallProgress, ModelFailure, ModelStore, ModelStoreError, NeededModel,
};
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
    /// The system's when `None`.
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
    /// without a byte).
    #[must_use]
    pub fn new(manifest: Manifest, dest: impl Into<PathBuf>) -> Self {
        Self {
            manifest: Arc::new(manifest),
            dest: dest.into(),
            timeouts: Timeouts::default(),
            free_space: None,
        }
    }

    /// The same, the disk's free space read through `free_space` instead of
    /// the system (a test with a full disk).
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
        failure: failure(error),
        reason: error.to_string(),
    }
}

/// What the user can do about `error`: the HUD says it in their words, the
/// reason goes to the log.
fn failure(error: &ModelsError) -> ModelFailure {
    match error {
        #[cfg(feature = "download")]
        ModelsError::Http { .. } => ModelFailure::Server,
        ModelsError::HttpStatus { .. } => ModelFailure::Server,
        ModelsError::SizeMismatch { .. }
        | ModelsError::ChecksumMismatch { .. }
        | ModelsError::Archive { .. } => ModelFailure::Damaged,
        ModelsError::NotEnoughSpace { .. } => ModelFailure::DiskFull,
        ModelsError::Busy(_) => ModelFailure::Busy,
        ModelsError::Io { source, .. } => match source.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => ModelFailure::DiskFull,
            _ => ModelFailure::Folder,
        },
        ModelsError::Parse(_) | ModelsError::UnknownModel(_) => ModelFailure::Other,
    }
}

/// The store's refusal when the models folder is not there: no folder is
/// created on a disk that may be absent (ADR-0243).
fn missing_folder(dest: &std::path::Path) -> ModelStoreError {
    ModelStoreError {
        failure: ModelFailure::Folder,
        reason: format!("the models folder {} is missing", dest.display()),
    }
}

fn join_error(error: &tokio::task::JoinError) -> ModelStoreError {
    ModelStoreError {
        failure: ModelFailure::Folder,
        reason: format!("the models folder could not be read: {error}"),
    }
}

#[async_trait]
impl ModelStore for ModelsFolder {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        let (manifest, dest) = (Arc::clone(&self.manifest), self.dest.clone());
        tokio::task::spawn_blocking(move || {
            if !dest.is_dir() {
                return Err(missing_folder(&dest));
            }
            manifest
                .needed()
                .map(|(model, part)| {
                    Ok(NeededModel {
                        model_id: model.id.clone(),
                        part,
                        lang: model.voice.as_ref().map(|voice| voice.lang),
                        size: model
                            .files
                            .iter()
                            .map(|file| jarvis_protocol::Bytes::new(file.size))
                            .sum(),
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
            if !dest.is_dir() {
                return Err(ModelsError::Io {
                    path: dest,
                    source: std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "the models folder is missing",
                    ),
                });
            }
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{ModelFailure, ModelsError, store_error};

    #[test]
    fn each_failure_says_what_the_user_can_do_about_it() {
        let cases = [
            (
                ModelsError::HttpStatus {
                    url: "https://example.invalid/m.gguf".into(),
                    status: 404,
                },
                ModelFailure::Server,
            ),
            (
                ModelsError::SizeMismatch {
                    name: "m.gguf".into(),
                    expected: 2,
                    actual: 1,
                },
                ModelFailure::Damaged,
            ),
            (
                ModelsError::Archive {
                    name: "voice.tar.bz2".into(),
                    reason: "truncated".into(),
                },
                ModelFailure::Damaged,
            ),
            (
                ModelsError::NotEnoughSpace {
                    folder: PathBuf::from("models"),
                    needed: 2,
                    available: 1,
                },
                ModelFailure::DiskFull,
            ),
            (
                ModelsError::Busy(PathBuf::from("models")),
                ModelFailure::Busy,
            ),
            (
                ModelsError::Io {
                    path: PathBuf::from("models"),
                    source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
                },
                ModelFailure::Folder,
            ),
            (
                ModelsError::Io {
                    path: PathBuf::from("models"),
                    source: std::io::Error::from(std::io::ErrorKind::StorageFull),
                },
                ModelFailure::DiskFull,
            ),
            (
                ModelsError::Io {
                    path: PathBuf::from("models"),
                    source: std::io::Error::from(std::io::ErrorKind::QuotaExceeded),
                },
                ModelFailure::DiskFull,
            ),
            (ModelsError::UnknownModel("m".into()), ModelFailure::Other),
        ];
        for (error, expected) in cases {
            let store = store_error(&error);
            assert_eq!(store.failure, expected, "{error}");
            assert_eq!(store.reason, error.to_string());
        }
    }
}
