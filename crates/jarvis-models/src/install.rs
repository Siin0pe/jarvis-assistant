//! Installs the models of a manifest into a destination folder.

use std::fs::{self, File, TryLockError};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tracing::{debug, info, warn};

use crate::download;
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::{Model, ModelFile, Sha256Digest, Unpack};
use crate::unpack;

/// The lock file of a destination folder, held while a run installs.
const LOCK_FILE: &str = ".lock";
/// The folder of partial downloads, kept between runs to resume them.
const PARTIAL_DIR: &str = ".partial";
/// In an unpacked model's folder, the SHA-256 of the archive it came from.
const ARCHIVE_MARKER: &str = ".archive.sha256";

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
    /// Creates `dest` if needed and takes its lock.
    ///
    /// # Errors
    ///
    /// [`ModelsError::Busy`] when another run holds the lock,
    /// [`ModelsError::Io`] when the folder or the lock cannot be created,
    /// [`ModelsError::Http`] when the HTTP client cannot start (no TLS).
    pub fn open(dest: impl Into<PathBuf>) -> Result<Self> {
        let dest = dest.into();
        fs::create_dir_all(&dest).map_err(io_error(&dest))?;
        let lock_path = dest.join(LOCK_FILE);
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(io_error(&lock_path))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(ModelsError::Busy(dest)),
            Err(TryLockError::Error(source)) => {
                return Err(ModelsError::Io {
                    path: lock_path,
                    source,
                });
            }
        }
        let client = reqwest::Client::builder()
            .user_agent(concat!("jarvis-models/", env!("CARGO_PKG_VERSION")))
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
        self.dest.join(&model.id)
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
        fs::create_dir_all(&dir).map_err(io_error(&dir))?;
        fs::rename(&part, &target).map_err(io_error(&target))?;
        self.clean_partial(model);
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
        match fs::read_to_string(&marker) {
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

        let staging = tempfile::Builder::new()
            .prefix(".unpack-")
            .tempdir_in(&self.dest)
            .map_err(io_error(&self.dest))?;
        let into = staging.path().to_path_buf();
        let name = file.name.clone();
        let archive = part.clone();
        tokio::task::spawn_blocking(move || match unpack {
            Unpack::TarBz2 => unpack::tar_bz2(&name, &archive, &into),
        })
        .await
        .map_err(|err| ModelsError::Archive {
            name: file.name.clone(),
            reason: err.to_string(),
        })??;
        write_synced(
            &staging.path().join(ARCHIVE_MARKER),
            &file.sha256.to_string(),
        )?;

        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(io_error(&dir))?;
        }
        let unpacked = staging.keep();
        fs::rename(&unpacked, &dir).map_err(io_error(&dir))?;
        fs::remove_file(&part).map_err(io_error(&part))?;
        self.clean_partial(model);
        info!(model = %model.id, file = %file.name, "installed");
        Ok(Outcome::Installed)
    }

    /// Downloads `file` into its partial file and returns its path.
    async fn fetch(&self, model: &Model, file: &ModelFile) -> Result<PathBuf> {
        let partial = self.dest.join(PARTIAL_DIR).join(&model.id);
        fs::create_dir_all(&partial).map_err(io_error(&partial))?;
        let part = partial.join(format!("{}.part", file.name));
        info!(model = %model.id, file = %file.name, bytes = file.size, "downloading");
        download::fetch(&self.client, file, &part).await?;
        Ok(part)
    }

    /// Removes the model's partial folder once empty; one left behind only
    /// costs an empty folder.
    fn clean_partial(&self, model: &Model) {
        let partial = self.dest.join(PARTIAL_DIR).join(&model.id);
        if let Err(err) = fs::remove_dir(&partial) {
            debug!(model = %model.id, error = %err, "partial folder kept");
        }
    }
}

/// Whether `path` holds exactly `file`: same size, then same SHA-256.
fn matches(path: &Path, file: &ModelFile) -> Result<bool> {
    let mut input = match File::open(path) {
        Ok(input) => input,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => {
            return Err(ModelsError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    let len = input.metadata().map_err(io_error(path))?.len();
    if len != file.size {
        warn!(file = %file.name, "the installed file has another size, replacing it");
        return Ok(false);
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = input.read(&mut buffer).map_err(io_error(path))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual = Sha256Digest::from(<[u8; 32]>::from(hasher.finalize()));
    if actual != file.sha256 {
        warn!(file = %file.name, "the installed file is corrupted, replacing it");
    }
    Ok(actual == file.sha256)
}

/// Writes `text` to a new file and flushes it to the disk.
fn write_synced(path: &Path, text: &str) -> Result<()> {
    use std::io::Write as _;
    let mut out = File::create(path).map_err(io_error(path))?;
    out.write_all(text.as_bytes()).map_err(io_error(path))?;
    out.sync_all().map_err(io_error(path))
}
