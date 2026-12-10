//! Installs the models of a manifest into a destination folder.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use jarvis_protocol::InstallProgress;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

use crate::digest::{Sha256Digest, hash_prefix};
use crate::download::{self, Fetched, Watch};
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::{Model, ModelFile, Unpack};
use crate::space::{FreeSpace, RESERVE, system_free_space};

mod folders;

use crate::installed::ARCHIVE_MARKER;
use crate::record;
use folders::{remove_leftovers, replace_with_archive};

/// The lock file of a destination folder, held while a run installs.
const LOCK_FILE: &str = ".lock";
/// The folder of partial downloads, kept between runs to resume them.
const PARTIAL_DIR: &str = ".partial";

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
    /// Stopped by the cancel token of [`Installer::install_watched`]; the
    /// bytes received are kept, and the next install resumes them.
    Stopped,
}

/// Downloads models into a destination folder, `<dest>/<id>/` per model.
///
/// It holds the folder's lock for its whole life, so two runs never write
/// the same file: a second one fails with [`ModelsError::Busy`].
pub struct Installer {
    client: reqwest::Client,
    dest: PathBuf,
    /// Where the free space of the disk is read, before a download.
    free_space: FreeSpace,
    _lock: File,
}

impl std::fmt::Debug for Installer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Installer")
            .field("dest", &self.dest)
            .finish_non_exhaustive()
    }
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
                source: source.into(),
            })?;
        Ok(Self {
            client,
            dest,
            free_space: Arc::new(system_free_space),
            _lock: lock,
        })
    }

    /// Reads the disk's free space through `free_space` instead of the
    /// system, for a test that needs a full disk (JAR-253).
    #[must_use]
    pub fn with_free_space(self, free_space: FreeSpace) -> Self {
        Self { free_space, ..self }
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
        self.install_watched(model, &|_| {}, &CancellationToken::new())
            .await
    }

    /// As [`Installer::install`], telling `progress` the bytes of the model
    /// on disk (its files one after the other: once at the start of each,
    /// then as they arrive) and the bytes received from the network by this
    /// call, and stopping when `cancel` fires: the download stops at once
    /// and the call returns [`Outcome::Stopped`], the bytes received kept.
    /// A token already cancelled stops the call before it hashes, records or
    /// creates anything; one that fires between two files stops before the
    /// next one. An archive already downloaded is unpacked first.
    ///
    /// Each file checked is recorded (`.<name>.sha256`), for [`installed`](crate::installed()).
    ///
    /// # Errors
    ///
    /// As [`Installer::install`].
    pub async fn install_watched(
        &self,
        model: &Model,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: &CancellationToken,
    ) -> Result<Outcome> {
        // Checked before every side effect: a pause asked before this run
        // does nothing at all, and one that arrives between two files leaves
        // those already done (and their records) and starts nothing for the
        // next one (AGENTS.md, « A cancelled task checks its token before
        // every side effect », JAR-281).
        if cancel.is_cancelled() {
            return Ok(Outcome::Stopped);
        }
        // A record's temporary file left by a crash.
        let dir = self.model_dir(model);
        blocking(&self.model_dir(model), move || record::clean(&dir)).await?;
        self.check_space(model).await?;
        let received = AtomicU64::new(0);
        let mut before = 0;
        let mut outcome = Outcome::AlreadyPresent;
        for file in &model.files {
            if cancel.is_cancelled() {
                return Ok(Outcome::Stopped);
            }
            let report = |on_disk: u64| {
                progress(InstallProgress {
                    on_disk: before + on_disk,
                    received: received.load(Ordering::Relaxed),
                });
            };
            let watch = Watch {
                progress: &report,
                received: &received,
                cancel,
            };
            let done = match file.unpack {
                // The manifest allows an archive only as the model's one file.
                Some(unpack) => self.install_archive(model, file, unpack, watch).await?,
                None => self.install_file(model, file, watch).await?,
            };
            match done {
                Outcome::Stopped => return Ok(Outcome::Stopped),
                Outcome::Installed => outcome = Outcome::Installed,
                Outcome::AlreadyPresent => {}
            }
            before += file.size;
        }
        Ok(outcome)
    }

    /// Refuses `model` when the disk has no room for what it still needs
    /// (JAR-253): before any byte is fetched, not after gigabytes. When the
    /// system cannot tell the free space, the install goes on.
    async fn check_space(&self, model: &Model) -> Result<()> {
        let (dest, model, free_space) = (
            self.dest.clone(),
            model.clone(),
            Arc::clone(&self.free_space),
        );
        let dir = self.model_dir(&model);
        let partial = self.partial_dir(&model);
        let reading = dest.clone();
        blocking(&reading, move || {
            let missing = missing_bytes(&model, &dir, &partial);
            if missing == 0 {
                return Ok(());
            }
            let needed = missing.saturating_add(RESERVE);
            match free_space(&dest) {
                Some(available) if available < needed => Err(ModelsError::NotEnoughSpace {
                    folder: dest,
                    needed,
                    available,
                }),
                Some(_) => Ok(()),
                None => {
                    warn!(folder = %dest.display(), "the free disk space is unknown, downloading anyway");
                    Ok(())
                }
            }
        })
        .await
    }

    async fn install_file(
        &self,
        model: &Model,
        file: &ModelFile,
        watch: Watch<'_>,
    ) -> Result<Outcome> {
        let dir = self.model_dir(model);
        let target = dir.join(&file.name);
        let (folder, expected) = (dir.clone(), file.clone());
        let present = blocking(&target, move || {
            let present = matches(&folder.join(&expected.name), &expected)?;
            if present {
                record::write(&folder, &expected)?;
            } else {
                record::remove(&folder, &expected)?;
            }
            Ok(present)
        })
        .await?;
        if present {
            debug!(model = %model.id, file = %file.name, "already present");
            (watch.progress)(file.size);
            return Ok(Outcome::AlreadyPresent);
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
        let (folder, checked) = (dir.clone(), file.clone());
        blocking(&target, move || record::write(&folder, &checked)).await?;
        self.clean_partial(model).await;
        info!(model = %model.id, file = %file.name, "installed");
        Ok(Outcome::Installed)
    }

    async fn install_archive(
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

/// The bytes `model` still has to write: its files that are not in place,
/// less what a download already kept in the partial folder. A file already
/// in place is counted as present (its hash is checked later, which needs
/// no space); an archive counts twice, once downloaded and once unpacked.
fn missing_bytes(model: &Model, dir: &Path, partial: &Path) -> u64 {
    let len = |path: PathBuf| fs::metadata(path).map_or(0, |meta| meta.len());
    model
        .files
        .iter()
        .map(|file| {
            let in_place = match file.unpack {
                Some(_) => fs::read_to_string(dir.join(crate::installed::ARCHIVE_MARKER))
                    .is_ok_and(|text| text.trim() == file.sha256.to_string()),
                None => len(dir.join(&file.name)) == file.size,
            };
            if in_place {
                return 0;
            }
            let kept = len(partial.join(format!("{}.part", file.name))).min(file.size);
            let download = file.size - kept;
            match file.unpack {
                Some(_) => download.saturating_add(file.size),
                None => download,
            }
        })
        .fold(0, u64::saturating_add)
}

/// Runs blocking file I/O about `path` on a blocking thread.
async fn blocking<T: Send + 'static>(
    path: &Path,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| ModelsError::Io {
            path: path.to_owned(),
            source: io::Error::other(err),
        })?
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
