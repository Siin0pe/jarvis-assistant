//! Installs the models of a manifest into a destination folder.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tracing::{debug, info, warn};

use crate::digest::{Sha256Digest, hash_prefix};
use crate::download;
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::{Model, ModelFile, Unpack};
use crate::unpack;

/// The lock file of a destination folder, held while a run installs.
const LOCK_FILE: &str = ".lock";
/// The folder of partial downloads, kept between runs to resume them.
const PARTIAL_DIR: &str = ".partial";
/// In an unpacked model's folder, the SHA-256 of the archive it came from.
const ARCHIVE_MARKER: &str = ".archive.sha256";
/// Prefix of the temporary folder an archive is unpacked into.
const STAGING_PREFIX: &str = ".unpack-";
/// Prefix of the temporary folder an old version is moved into.
const OLD_PREFIX: &str = ".old-";

/// How long a download waits before it fails (decided 2026-12-05,
/// JAR-82). There is no limit on the whole download: a large model may
/// take long. A download that times out is not tried again by itself: the
/// error names the file, and the next run resumes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeouts {
    /// To open the connection.
    pub connect: Duration,
    /// Without a single byte received, headers or body.
    pub idle: Duration,
}

impl Default for Timeouts {
    /// 30 s to connect, 60 s without a byte.
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(30),
            idle: Duration::from_secs(60),
        }
    }
}

/// What [`Installer::install`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Every file was already there and checked: nothing was downloaded.
    AlreadyPresent,
    /// At least one file was downloaded.
    Installed,
}

/// Downloads models into a destination folder, `<dest>/<id>/` per model.
///
/// It holds the folder's lock for its whole life, so two runs never write
/// the same file: a second one fails with [`ModelsError::Busy`].
#[derive(Debug)]
pub struct Installer {
    client: reqwest::Client,
    dest: PathBuf,
    _lock: File,
}

impl Installer {
    /// Creates `dest` if needed and takes its lock, with the default
    /// [`Timeouts`].
    ///
    /// # Errors
    ///
    /// As [`Installer::open_with`].
    pub fn open(dest: impl Into<PathBuf>) -> Result<Self> {
        Self::open_with(dest, Timeouts::default())
    }

    /// Creates `dest` if needed and takes its lock; downloads wait as long
    /// as `timeouts` says.
    ///
    /// Blocking file I/O (the folder, the lock, the leftovers of a killed
    /// run): an async caller runs it on a blocking thread.
    ///
    /// # Errors
    ///
    /// [`ModelsError::Busy`] when another run holds the lock,
    /// [`ModelsError::Io`] when the folder or the lock cannot be created,
    /// [`ModelsError::Http`] when the HTTP client cannot start (no TLS).
    pub fn open_with(dest: impl Into<PathBuf>, timeouts: Timeouts) -> Result<Self> {
        let dest = dest.into();
        fs::create_dir_all(&dest).map_err(io_error(&dest))?;
        let lock_path = dest.join(LOCK_FILE);
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io_error(&lock_path))?;
        lock.try_lock().map_err(|err| match err {
            TryLockError::WouldBlock => ModelsError::Busy(dest.clone()),
            TryLockError::Error(source) => ModelsError::Io {
                path: lock_path,
                source,
            },
        })?;
        remove_leftovers(&dest)?;
        let client = reqwest::Client::builder()
            .user_agent(concat!("jarvis-models/", env!("CARGO_PKG_VERSION")))
            .redirect(redirect_policy())
            .connect_timeout(timeouts.connect)
            .read_timeout(timeouts.idle)
            .build()
            .map_err(|source| ModelsError::Http {
                url: String::new(),
                source,
            })?;
        Ok(Self {
            client,
            dest,
            _lock: lock,
        })
    }

    /// The destination folder.
    #[must_use]
    pub fn dest(&self) -> &Path {
        &self.dest
    }

    /// The folder of `model`: `<dest>/<id>/`.
    #[must_use]
    pub fn model_dir(&self, model: &Model) -> PathBuf {
        model.dir_in(&self.dest)
    }

    /// Installs `model`, unless it is already there.
    ///
    /// A plain file already in place is hashed again and kept only if it
    /// matches; an unpacked archive is trusted when its folder records the
    /// archive's SHA-256 (written last, after every file). A download that
    /// an earlier run left unfinished is resumed.
    ///
    /// A file goes into place only once complete and checked: downloaded to
    /// a partial file, flushed to the disk, then renamed. An archive is
    /// unpacked into a temporary folder, which then replaces the model's
    /// folder. So an interruption leaves either the old file or the new
    /// one, never a mix.
    ///
    /// # Errors
    ///
    /// Those of the download ([`ModelsError::Http`],
    /// [`ModelsError::HttpStatus`], [`ModelsError::SizeMismatch`],
    /// [`ModelsError::ChecksumMismatch`]), of the archive
    /// ([`ModelsError::Archive`]) and of the disk ([`ModelsError::Io`]).
    pub async fn install(&self, model: &Model) -> Result<Outcome> {
        match model.files.as_slice() {
            [
                file @ ModelFile {
                    unpack: Some(unpack),
                    ..
                },
            ] => self.install_archive(model, file, *unpack).await,
            files => {
                let mut outcome = Outcome::AlreadyPresent;
                for file in files {
                    if self.install_file(model, file).await? == Outcome::Installed {
                        outcome = Outcome::Installed;
                    }
                }
                Ok(outcome)
            }
        }
    }

    async fn install_file(&self, model: &Model, file: &ModelFile) -> Result<Outcome> {
        let dir = self.model_dir(model);
        let target = dir.join(&file.name);
        let (path, expected) = (target.clone(), file.clone());
        let present = tokio::task::spawn_blocking(move || matches(&path, &expected))
            .await
            .map_err(|err| ModelsError::Io {
                path: target.clone(),
                source: io::Error::other(err),
            })??;
        if present {
            debug!(model = %model.id, file = %file.name, "already present");
            return Ok(Outcome::AlreadyPresent);
        }
        let part = self.fetch(model, file).await?;
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(io_error(&dir))?;
        tokio::fs::rename(&part, &target)
            .await
            .map_err(io_error(&target))?;
        self.clean_partial(model).await;
        info!(model = %model.id, file = %file.name, "installed");
        Ok(Outcome::Installed)
    }

    async fn install_archive(
        &self,
        model: &Model,
        file: &ModelFile,
        unpack: Unpack,
    ) -> Result<Outcome> {
        let dir = self.model_dir(model);
        let marker = dir.join(ARCHIVE_MARKER);
        match tokio::fs::read_to_string(&marker).await {
            Ok(text) if text.trim() == file.sha256.to_string() => {
                debug!(model = %model.id, "already present");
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
        let part = self.fetch(model, file).await?;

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

    /// `<dest>/.partial/<id>/`: the model's unfinished downloads.
    fn partial_dir(&self, model: &Model) -> PathBuf {
        self.dest.join(PARTIAL_DIR).join(&model.id)
    }

    /// Downloads `file` into its partial file and returns its path.
    async fn fetch(&self, model: &Model, file: &ModelFile) -> Result<PathBuf> {
        let partial = self.partial_dir(model);
        tokio::fs::create_dir_all(&partial)
            .await
            .map_err(io_error(&partial))?;
        let part = partial.join(format!("{}.part", file.name));
        info!(model = %model.id, file = %file.name, bytes = file.size, "downloading");
        download::fetch(&self.client, file, &part).await?;
        Ok(part)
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

/// Follows at most 10 redirects (reqwest's default), never to an address
/// the manifest could not hold: a redirect to plain `http` is refused.
fn redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            attempt.error("too many redirects")
        } else if crate::manifest::allowed_url(attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("redirect to an address that is not https")
        }
    })
}

/// Whether `path` holds exactly `file`: same size, then same SHA-256.
fn matches(path: &Path, file: &ModelFile) -> Result<bool> {
    let len = match fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => {
            return Err(ModelsError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    if len != file.size {
        warn!(file = %file.name, "the installed file has another size, replacing it");
        return Ok(false);
    }
    let actual = Sha256Digest::of(hash_prefix(path, len).map_err(io_error(path))?);
    if actual != file.sha256 {
        warn!(file = %file.name, "the installed file is corrupted, replacing it");
    }
    Ok(actual == file.sha256)
}

/// Unpacks `archive` into a temporary folder, then swaps it with `dir`:
/// the old folder is moved aside, the new one renamed in, and only then is
/// the old one deleted. If the rename fails, the old folder is put back,
/// and the temporary folders are deleted when dropped.
fn replace_with_archive(
    dest: &Path,
    dir: &Path,
    name: &str,
    archive: &Path,
    unpack: Unpack,
    sha256: Sha256Digest,
) -> Result<()> {
    let staging = temp_dir(dest, STAGING_PREFIX)?;
    match unpack {
        Unpack::TarBz2 => unpack::tar_bz2(name, archive, staging.path())?,
    }
    // Written last: a folder without it is never taken as installed.
    write_synced(&staging.path().join(ARCHIVE_MARKER), &sha256.to_string())?;

    let old = temp_dir(dest, OLD_PREFIX)?;
    let aside = old.path().join("model");
    let moved_aside = match fs::rename(dir, &aside) {
        Ok(()) => true,
        Err(err) if err.kind() == io::ErrorKind::NotFound => false,
        Err(source) => {
            return Err(ModelsError::Io {
                path: dir.to_owned(),
                source,
            });
        }
    };
    if let Err(source) = fs::rename(staging.path(), dir) {
        if moved_aside && let Err(err) = fs::rename(&aside, dir) {
            warn!(error = %err, "the old model folder could not be put back");
        }
        return Err(ModelsError::Io {
            path: dir.to_owned(),
            source,
        });
    }
    // `staging` is now `dir`: dropping it finds nothing to delete. `old`
    // deletes the old version.
    Ok(())
}

fn temp_dir(dest: &Path, prefix: &str) -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(dest)
        .map_err(io_error(dest))
}

/// Deletes the temporary folders a run killed mid-install left in `dest`.
fn remove_leftovers(dest: &Path) -> Result<()> {
    for entry in fs::read_dir(dest).map_err(io_error(dest))? {
        let entry = entry.map_err(io_error(dest))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(STAGING_PREFIX) || name.starts_with(OLD_PREFIX) {
            let path = entry.path();
            if let Err(err) = fs::remove_dir_all(&path) {
                warn!(path = %path.display(), error = %err, "a leftover folder could not be deleted");
            }
        }
    }
    Ok(())
}

/// Writes `text` to a new file and flushes it to the disk.
fn write_synced(path: &Path, text: &str) -> Result<()> {
    use std::io::Write as _;
    let mut out = File::create(path).map_err(io_error(path))?;
    out.write_all(text.as_bytes()).map_err(io_error(path))?;
    out.sync_all().map_err(io_error(path))
}
