//! What an install downloads and puts into place: a model's files and the
//! folder an archive unpacks into.

use std::io;
use std::path::PathBuf;

use tracing::{debug, info, warn};

use crate::download::{self, Fetched, Watch};
use crate::error::{ModelsError, Result, io_error};
use crate::installed::ARCHIVE_MARKER;
use crate::manifest::{Model, ModelFile, Unpack};
use crate::record;

use super::Installer;
use super::folders::replace_with_archive;
use super::io::blocking;
use super::read::{LocalFile, Match, matches, reuse_from_sibling};
use super::state::Outcome;

impl Installer {
    pub(super) async fn install_file(
        &self,
        model: &Model,
        file: &ModelFile,
        watch: Watch<'_>,
    ) -> Result<Outcome> {
        let dir = self.model_dir(model);
        let target = dir.join(&file.name);
        // Owned copies moved into the blocking task: `self`, `dir` and `file`
        // stay borrowed here for the download fallback below.
        let (dest, folder, expected) = (self.dest.clone(), dir.clone(), file.clone());
        let cancel = watch.cancel.clone();
        let local = blocking(&target, move || {
            match matches(&folder.join(&expected.name), &expected, &cancel)? {
                Match::Same => {
                    record::write(&folder, &expected)?;
                    return Ok(LocalFile::Present);
                }
                // The file and its record stay: nothing says it changed.
                Match::Stopped => return Ok(LocalFile::Stopped),
                Match::Differs => {}
            }
            record::remove(&folder, &expected)?;
            reuse_from_sibling(&dest, &folder, &expected, &cancel)
        })
        .await?;
        match local {
            LocalFile::Present => {
                debug!(model = %model.id, file = %file.name, "already present");
                (watch.progress)(file.size);
                return Ok(Outcome::AlreadyPresent);
            }
            LocalFile::Reused => {
                (watch.progress)(file.size);
                info!(model = %model.id, file = %file.name, "reused from sibling model");
                return Ok(Outcome::Installed);
            }
            LocalFile::Stopped => return Ok(Outcome::Stopped),
            LocalFile::Missing => {}
        }
        let Some(part) = self.fetch(model, file, watch).await? else {
            return Ok(Outcome::Stopped);
        };
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(io_error(&dir))?;
        tokio::fs::rename(&part, &target)
            .await
            .map_err(io_error(&target))?;
        // A copy: the blocking task takes its own, the model keeps its file.
        let checked = file.clone();
        blocking(&target, move || record::write(&dir, &checked)).await?;
        self.clean_partial(model).await;
        info!(model = %model.id, file = %file.name, "installed");
        Ok(Outcome::Installed)
    }

    pub(super) async fn install_archive(
        &self,
        model: &Model,
        file: &ModelFile,
        unpack: Unpack,
        watch: Watch<'_>,
    ) -> Result<Outcome> {
        let dir = self.model_dir(model);
        let marker = dir.join(ARCHIVE_MARKER);
        match tokio::fs::read_to_string(&marker).await {
            Ok(text) if text.trim() == file.sha256.to_string() => {
                debug!(model = %model.id, "already present");
                (watch.progress)(file.size);
                return Ok(Outcome::AlreadyPresent);
            }
            Ok(_) => warn!(model = %model.id, "another version is installed, replacing it"),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(ModelsError::Io {
                    path: marker,
                    source,
                });
            }
        }
        let Some(part) = self.fetch(model, file, watch).await? else {
            return Ok(Outcome::Stopped);
        };

        // Copies: the blocking task takes its own; `file` and `part` are read after it.
        let (dest, name, sha256) = (self.dest.clone(), file.name.clone(), file.sha256);
        let archive = part.clone();
        tokio::task::spawn_blocking(move || {
            replace_with_archive(&dest, &dir, &name, &archive, unpack, sha256)
        })
        .await
        .map_err(|err| ModelsError::Archive {
            name: file.name.clone(),
            reason: err.to_string(),
        })??;
        // Installed: a partial file left behind (held open by an antivirus)
        // only costs space, it does not undo the install.
        if let Err(err) = tokio::fs::remove_file(&part).await {
            warn!(model = %model.id, error = %err, "the downloaded archive could not be deleted");
        }
        self.clean_partial(model).await;
        info!(model = %model.id, file = %file.name, "installed");
        Ok(Outcome::Installed)
    }

    /// Downloads `file` into its partial file and returns its path, or
    /// `None` when `watch`'s token stopped it.
    async fn fetch(
        &self,
        model: &Model,
        file: &ModelFile,
        watch: Watch<'_>,
    ) -> Result<Option<PathBuf>> {
        let partial = self.partial_dir(model);
        tokio::fs::create_dir_all(&partial)
            .await
            .map_err(io_error(&partial))?;
        let part = partial.join(format!("{}.part", file.name));
        info!(model = %model.id, file = %file.name, bytes = file.size, "downloading");
        match download::fetch(&self.client, file, &part, watch).await? {
            Fetched::Done => Ok(Some(part)),
            Fetched::Stopped => {
                info!(model = %model.id, file = %file.name, "download stopped");
                Ok(None)
            }
        }
    }

    /// Removes the model's partial folder once empty; one left behind only
    /// costs an empty folder.
    async fn clean_partial(&self, model: &Model) {
        let partial = self.partial_dir(model);
        if let Err(err) = tokio::fs::remove_dir(&partial).await {
            debug!(model = %model.id, error = %err, "partial folder kept");
        }
    }
}
