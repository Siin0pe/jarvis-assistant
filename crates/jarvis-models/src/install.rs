//! Installs the models of a manifest into a destination folder.

use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use jarvis_protocol::InstallProgress;
use tokio_util::sync::CancellationToken;

use crate::download::Watch;
use crate::error::{ModelsError, Result, io_error};
use crate::installed::PARTIAL_DIR;
use crate::leftovers;
use crate::manifest::Model;
use crate::space::{FreeSpace, system_free_space};

mod check;
mod download;
mod folders;
mod io;
mod read;
mod state;

use crate::record;
use folders::remove_leftovers;
use io::blocking;
pub use state::{Outcome, Timeouts};

/// The lock file of a destination folder, held while a run installs.
const LOCK_FILE: &str = ".lock";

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
        leftovers::remove(&dest);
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
    /// system, for a test that needs a full disk.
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
    /// call, and stopping when `cancel` fires: the hash of a file or its
    /// download stops at once and the call returns [`Outcome::Stopped`], the
    /// bytes received kept.
    /// A token already cancelled stops the call before it hashes, records or
    /// creates anything; one that fires between two files stops before the
    /// next one. An archive already downloaded is hashed, then unpacked: a
    /// cancel during the hash stops before the unpacking.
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
        // every side effect »).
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
                    on_disk: jarvis_protocol::Bytes::new(before + on_disk),
                    received: jarvis_protocol::Bytes::new(received.load(Ordering::Relaxed)),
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

    /// `<dest>/.partial/<id>/`: the model's unfinished downloads.
    fn partial_dir(&self, model: &Model) -> PathBuf {
        self.dest.join(PARTIAL_DIR).join(&model.id)
    }
}

/// Follows at most 10 redirects (reqwest's default), never to an address
/// a listed file may not have (`allowed_url`): a redirect to plain `http`
/// is refused.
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::AtomicU64;

    use tokio_util::sync::CancellationToken;

    use super::{Installer, Outcome, record};
    use crate::download::Watch;
    use crate::manifest::{Model, ModelFile};

    #[tokio::test]
    async fn a_stop_during_the_check_keeps_the_installed_file_and_its_record() {
        let file = ModelFile {
            name: "m.bin".to_owned(),
            url: "https://example.invalid/m.bin".to_owned(),
            size: 3,
            sha256: crate::Sha256Digest::from([0; 32]),
            unpack: None,
        };
        let model = Model {
            id: "m".to_owned(),
            description: "test model".to_owned(),
            license: "MIT".to_owned(),
            homepage: "https://example.com".to_owned(),
            files: vec![file.clone()],
            voice: None,
            app: None,
        };
        let dest = tempfile::tempdir().unwrap();
        let installer = Installer::open(dest.path()).unwrap();
        let dir = installer.model_dir(&model);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("m.bin"), b"abc").unwrap();
        record::write(&dir, &file).unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let received = AtomicU64::new(0);
        let watch = Watch {
            progress: &|_| {},
            received: &received,
            cancel: &cancel,
        };

        let outcome = installer.install_file(&model, &file, watch).await.unwrap();

        assert_eq!(outcome, Outcome::Stopped);
        assert!(record::holds(&dir, &file).unwrap());
    }
}
