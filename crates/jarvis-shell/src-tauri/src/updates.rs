//! The update's side of the shell (JAR-36, ADR-0066): the [`Updater`] port
//! over `tauri-plugin-updater`, the one place that touches it, and the notes
//! a version leaves for its first start.
//!
//! The plugin refuses to start without the public key of the update
//! signature, and the key is not in the repository: the release workflow
//! injects it into the configuration (`plugins.updater.pubkey`, JAR-35). A
//! build without it registers no plugin and answers `unavailable`, never an
//! error.

use std::path::PathBuf;
use std::sync::OnceLock;

use async_trait::async_trait;
use jarvis_protocol::{
    AvailableUpdate, DownloadOutcome, UpdateChannel, UpdateNotes, Updater, UpdaterError,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt as _};
use tokio_util::sync::CancellationToken;

/// Where the stable releases publish what is installed next: the file
/// `tauri-action` joins to the Release GitHub marks latest.
pub(crate) const LIVE_ENDPOINT: &str =
    "https://github.com/Siin0pe/jarvis-assistant/releases/latest/download/latest.json";

/// Where the beta releases publish it: a fixed `beta` Release the workflow
/// updates, because `releases/latest` only sees Releases that are not
/// pre-releases (JAR-254).
pub(crate) const BETA_ENDPOINT: &str =
    "https://github.com/Siin0pe/jarvis-assistant/releases/download/beta/latest-beta.json";

/// The endpoints `channel` follows, in the order they are asked (JAR-254): a
/// beta build takes a beta release first, then a stable one.
pub(crate) fn endpoints(channel: UpdateChannel) -> &'static [&'static str] {
    const LIVE: &[&str] = &[LIVE_ENDPOINT];
    const BETA: &[&str] = &[BETA_ENDPOINT, LIVE_ENDPOINT];
    match channel {
        UpdateChannel::Live => LIVE,
        UpdateChannel::Beta => BETA,
    }
}

/// Why a build with no key cannot update itself.
const NO_KEY: &str = "this build has no update key: only the builds of a release update themselves";

/// Whether the configuration carries the public key of the update signature.
pub(crate) fn has_update_key(config: &tauri::Config) -> bool {
    config
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(serde_json::Value::as_str)
        .is_some_and(|key| !key.trim().is_empty())
}

/// What a check found, and what its download brought.
#[derive(Default)]
struct Found {
    update: Option<Update>,
    /// The package, downloaded and verified.
    bytes: Option<Vec<u8>>,
}

/// The [`Updater`] of the application: bound to the Tauri application once
/// it exists, which is after the core is assembled.
#[derive(Default)]
pub struct TauriUpdater {
    app: OnceLock<AppHandle>,
    found: Mutex<Found>,
}

impl std::fmt::Debug for TauriUpdater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TauriUpdater")
            .field("bound", &self.app.get().is_some())
            .finish_non_exhaustive()
    }
}

impl TauriUpdater {
    /// An updater not yet bound to the application: it says `unavailable`
    /// until [`bind`](Self::bind).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Gives the updater the application, once Tauri is built. When the build
    /// has a key, its plugin is registered here, before any check.
    ///
    /// # Errors
    ///
    /// The plugin could not be registered.
    pub fn bind(&self, app: &AppHandle) -> tauri::Result<()> {
        if has_update_key(app.config()) {
            app.plugin(tauri_plugin_updater::Builder::new().build())?;
        }
        if self.app.set(app.clone()).is_err() {
            tracing::debug!("the updater was bound twice: the first application is kept");
        }
        Ok(())
    }

    /// The application, when this build can update itself.
    fn app(&self) -> Result<&AppHandle, UpdaterError> {
        let app = self
            .app
            .get()
            .ok_or_else(|| UpdaterError::Unavailable("Jarvis is still starting".to_owned()))?;
        if has_update_key(app.config()) {
            Ok(app)
        } else {
            Err(UpdaterError::Unavailable(NO_KEY.to_owned()))
        }
    }
}

/// An update error, as the reason shown in the HUD.
fn failed(error: &tauri_plugin_updater::Error) -> UpdaterError {
    UpdaterError::Failed(error.to_string())
}

#[async_trait]
impl Updater for TauriUpdater {
    fn current_version(&self) -> String {
        self.app.get().map_or_else(
            || env!("CARGO_PKG_VERSION").to_owned(),
            |app| app.package_info().version.to_string(),
        )
    }

    async fn check(&self, channel: UpdateChannel) -> Result<Option<AvailableUpdate>, UpdaterError> {
        let app = self.app()?;
        // Each endpoint gets its own updater: the plugin stops at the first
        // manifest it parses, even when that version is not newer than the
        // running one, so one list would hide a stable release behind an
        // older beta (JAR-254).
        let mut found: Option<Update> = None;
        let mut answered = false;
        let mut last_error = None;
        for endpoint in endpoints(channel) {
            let endpoint = endpoint
                .parse()
                .map_err(|error| UpdaterError::Failed(format!("{error}")))?;
            let updater = app
                .updater_builder()
                .endpoints(vec![endpoint])
                .and_then(tauri_plugin_updater::UpdaterBuilder::build)
                .map_err(|error| failed(&error))?;
            match updater.check().await {
                Ok(Some(update)) => {
                    found = Some(update);
                    break;
                }
                Ok(None) => answered = true,
                Err(error) => last_error = Some(error),
            }
        }
        let mut state = self.found.lock();
        // A newer check replaces what an older one downloaded.
        *state = Found {
            update: found.clone(),
            bytes: None,
        };
        if let Some(update) = found {
            return Ok(Some(AvailableUpdate {
                version: update.version,
                notes: update.body.unwrap_or_default(),
            }));
        }
        if answered {
            return Ok(None);
        }
        last_error.map_or(Ok(None), |error| Err(failed(&error)))
    }

    async fn download(
        &self,
        progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<DownloadOutcome, UpdaterError> {
        let update = self
            .found
            .lock()
            .update
            .clone()
            .ok_or_else(|| UpdaterError::Failed("no update was found first".to_owned()))?;
        let mut done = 0_u64;
        let download = update.download(
            |chunk, total| {
                done = done.saturating_add(u64::try_from(chunk).unwrap_or(u64::MAX));
                progress(done, total);
            },
            || {},
        );
        // The download verifies the signature: a package that does not match
        // the key is an error, and nothing is kept.
        let bytes = tokio::select! {
            () = cancel.cancelled() => return Ok(DownloadOutcome::Stopped),
            bytes = download => bytes.map_err(|error| failed(&error))?,
        };
        self.found.lock().bytes = Some(bytes);
        Ok(DownloadOutcome::Done)
    }

    async fn install(&self, restart: bool) -> Result<(), UpdaterError> {
        let app = self.app()?.clone();
        let (update, bytes) = {
            let mut found = self.found.lock();
            match (found.update.clone(), found.bytes.take()) {
                (Some(update), Some(bytes)) => (update, bytes),
                _ => return Err(UpdaterError::Failed("no update was downloaded".to_owned())),
            }
        };
        // The installer may close this process: it runs off the runtime.
        tokio::task::spawn_blocking(move || update.install(bytes))
            .await
            .map_err(|error| UpdaterError::Failed(format!("the install task failed: {error}")))?
            .map_err(|error| failed(&error))?;
        // On Windows the installer has taken over and ended Jarvis already;
        // elsewhere the new version runs at the next launch.
        if restart {
            app.restart();
        }
        Ok(())
    }
}

/// An [`Updater`] for a build with no Tauri application (the tests): always
/// `unavailable`.
#[derive(Debug, Default)]
pub struct NoUpdater;

#[async_trait]
impl Updater for NoUpdater {
    fn current_version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }

    async fn check(
        &self,
        _channel: UpdateChannel,
    ) -> Result<Option<AvailableUpdate>, UpdaterError> {
        Err(UpdaterError::Unavailable(NO_KEY.to_owned()))
    }

    async fn download(
        &self,
        _progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<DownloadOutcome, UpdaterError> {
        Err(UpdaterError::Unavailable(NO_KEY.to_owned()))
    }

    async fn install(&self, _restart: bool) -> Result<(), UpdaterError> {
        Err(UpdaterError::Unavailable(NO_KEY.to_owned()))
    }
}

/// What the notes file holds.
#[derive(Serialize, Deserialize)]
struct Kept {
    version: String,
    notes: String,
}

/// The release notes of the version about to be installed, in a file of the
/// data folder until that version runs.
#[derive(Debug)]
pub(crate) struct UpdateNotesFile {
    path: PathBuf,
}

impl UpdateNotesFile {
    /// The notes kept in `path`.
    #[must_use]
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl UpdateNotes for UpdateNotesFile {
    fn keep(&self, version: &str, notes: &str) -> Result<(), String> {
        let kept = Kept {
            version: version.to_owned(),
            notes: notes.to_owned(),
        };
        let json = serde_json::to_vec(&kept).map_err(|error| error.to_string())?;
        std::fs::write(&self.path, json)
            .map_err(|error| format!("{}: {error}", self.path.display()))
    }

    fn take(&self, running: &str) -> Option<String> {
        let bytes = std::fs::read(&self.path).ok()?;
        let kept: Kept = serde_json::from_slice(&bytes).ok()?;
        if kept.version != running {
            return None;
        }
        // Shown once: a file that cannot be removed would show again.
        std::fs::remove_file(&self.path).ok()?;
        Some(kept.notes)
    }
}

#[cfg(test)]
mod tests;
