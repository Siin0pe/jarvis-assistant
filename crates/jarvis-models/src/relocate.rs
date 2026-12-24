//! `ModelsRelocation` over the disk (`ADR-0128`): reads the models folder,
//! checks a destination, copies and verifies every file into it, and
//! deletes what a previous move left behind at the next start.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    ModelsFolderCopy, ModelsFolderDestination, ModelsFolderError, ModelsFolderFailure,
    ModelsFolderInfo, ModelsFolderProgress, ModelsRelocation,
};
use tokio_util::sync::CancellationToken;

use crate::space::{FreeSpace, system_free_space};

mod check;
mod copy;
mod io;

/// The models folder on the disk: `current` in use, `default` for
/// `<data>/models/`, and the folders a destination may not sit in
/// (Jarvis's data and installation folders).
#[derive(Clone)]
pub struct DiskModelsLocation {
    current: std::path::PathBuf,
    default: std::path::PathBuf,
    forbidden: Vec<std::path::PathBuf>,
    free_space: FreeSpace,
}

impl std::fmt::Debug for DiskModelsLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiskModelsLocation")
            .field("current", &self.current)
            .field("default", &self.default)
            .finish_non_exhaustive()
    }
}

impl DiskModelsLocation {
    /// The models folder `current` in use, the `default` folder, and the
    /// `forbidden` folders a chosen destination may not sit in.
    #[must_use]
    pub fn new(
        current: impl Into<std::path::PathBuf>,
        default: impl Into<std::path::PathBuf>,
        forbidden: Vec<std::path::PathBuf>,
    ) -> Self {
        Self {
            current: current.into(),
            default: default.into(),
            forbidden,
            free_space: Arc::new(system_free_space),
        }
    }

    /// Reads the disk's free space through `free_space` instead of the
    /// system, for a test with a full disk.
    #[must_use]
    pub fn with_free_space(mut self, free_space: FreeSpace) -> Self {
        self.free_space = free_space;
        self
    }
}

#[async_trait]
impl ModelsRelocation for DiskModelsLocation {
    async fn info(&self) -> Result<ModelsFolderInfo, ModelsFolderError> {
        let (current, default, free_space) = (
            self.current.clone(),
            self.default.clone(),
            Arc::clone(&self.free_space),
        );
        tokio::task::spawn_blocking(move || check::info(&current, &default, &free_space))
            .await
            .map_err(|err| join_error(&err))?
    }

    async fn check(&self, chosen: Option<&str>) -> ModelsFolderDestination {
        let (current, default, forbidden, free_space, chosen) = (
            self.current.clone(),
            self.default.clone(),
            self.forbidden.clone(),
            Arc::clone(&self.free_space),
            chosen.map(str::to_owned),
        );
        let fallback = chosen.clone().unwrap_or_default();
        match tokio::task::spawn_blocking(move || {
            check::check(
                &current,
                &default,
                &forbidden,
                &free_space,
                chosen.as_deref(),
            )
        })
        .await
        {
            Ok(destination) => destination,
            Err(err) => ModelsFolderDestination {
                folder: fallback,
                needed_bytes: jarvis_protocol::Bytes::new(0),
                free_bytes: None,
                failure: Some(join_error(&err).failure),
            },
        }
    }

    async fn copy(
        &self,
        chosen: Option<&str>,
        progress: Arc<dyn Fn(ModelsFolderProgress) + Send + Sync>,
        cancel: CancellationToken,
    ) -> Result<ModelsFolderCopy, ModelsFolderError> {
        let (current, default, forbidden, free_space, chosen) = (
            self.current.clone(),
            self.default.clone(),
            self.forbidden.clone(),
            Arc::clone(&self.free_space),
            chosen.map(str::to_owned),
        );
        tokio::task::spawn_blocking(move || {
            copy::copy(
                &current,
                &default,
                &forbidden,
                &free_space,
                chosen.as_deref(),
                progress.as_ref(),
                &cancel,
            )
        })
        .await
        .map_err(|err| join_error(&err))?
    }

    async fn cleanup(&self, previous: &str) -> Result<(), ModelsFolderError> {
        let (current, previous) = (self.current.clone(), previous.to_owned());
        tokio::task::spawn_blocking(move || copy::cleanup(&current, &previous))
            .await
            .map_err(|err| join_error(&err))?
    }
}

/// The bytes a models folder holds, its lock left out; 0 when it is absent or
/// cannot be read. Blocking.
#[must_use]
pub fn held_bytes(folder: &std::path::Path) -> u64 {
    io::tree(folder).ok().flatten().map_or(0, |tree| tree.total)
}

fn join_error(error: &tokio::task::JoinError) -> ModelsFolderError {
    ModelsFolderError::new(
        ModelsFolderFailure::Other,
        format!("the models folder task failed: {error}"),
    )
}
