//! The update of Jarvis (spec §6.8, EF-17): what the HUD shows of it
//! ([`UpdateState`]) and the port the core drives it through ([`Updater`]).

use async_trait::async_trait;
use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

/// Which releases a build follows. The build's channel is compiled
/// in from the release tag (`JARVIS_UPDATE_CHANNEL`), and the user may change
/// it in the settings. A beta build also receives the stable releases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName)]
#[serde(rename_all = "snake_case")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum UpdateChannel {
    /// Stable releases only: the `latest.json` of the release GitHub marks
    /// latest.
    Live,
    /// Beta releases first, then stable ones: `latest-beta.json`, then
    /// `latest.json`, so a beta build follows the betas and receives the
    /// stable releases too.
    Beta,
}

/// The channel this build follows unless the user changes it: the release
/// workflow compiles `JARVIS_UPDATE_CHANNEL` in, `beta` for a
/// `vX.Y.Z-beta.N` tag and `live` otherwise.
pub(crate) const COMPILED_CHANNEL: UpdateChannel =
    channel_named(option_env!("JARVIS_UPDATE_CHANNEL"));

/// The channel `name` stands for, `live` when there is none. A `const fn`
/// because `str` cannot be matched or compared with `==` in a constant yet
/// (rust-lang/rust#143874): the bytes are compared by hand.
const fn channel_named(name: Option<&str>) -> UpdateChannel {
    const fn same(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    match name {
        None => UpdateChannel::Live,
        Some(name) if same(name, "live") => UpdateChannel::Live,
        Some(name) if same(name, "beta") => UpdateChannel::Beta,
        Some(_) => panic!("JARVIS_UPDATE_CHANNEL is `live`, `beta`, or unset"),
    }
}

impl Default for UpdateChannel {
    fn default() -> Self {
        COMPILED_CHANNEL
    }
}

/// Where the update of Jarvis stands (§6.8). Downloaded in the background,
/// installed at restart, never during a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "phase",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum UpdateState {
    /// Nothing to install.
    UpToDate {
        /// Last check, in milliseconds since the Unix epoch.
        checked_at_ms: Option<crate::Timestamp>,
    },
    /// Checking.
    Checking,
    /// A version is downloading.
    Downloading {
        /// The new version.
        version: String,
        /// Bytes downloaded.
        done_bytes: crate::Bytes,
        /// Size, when known.
        total_bytes: Option<crate::Bytes>,
    },
    /// Downloaded and verified: installed at the next restart, or now by
    /// `update.install`.
    Ready {
        /// The new version.
        version: String,
        /// Release notes, Markdown.
        notes: String,
        /// Size of the package, when the download reported it.
        size_bytes: Option<crate::Bytes>,
    },
    /// Just installed: sent once, at the first start of the new version,
    /// so the HUD shows the notes.
    Installed {
        /// The installed version.
        version: String,
        /// Release notes, Markdown.
        notes: String,
    },
    /// The check or the download failed; retried at the next check.
    Failed {
        /// What went wrong.
        reason: String,
    },
    /// This build cannot update itself, and says why: a build with no update
    /// key (a development build, a branch's build), or a system the updater
    /// does not support. Not a failure: nothing is retried.
    Unavailable {
        /// Why, in a sentence.
        reason: String,
    },
}

/// A version the updater found, newer than the running one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableUpdate {
    /// The new version, `x.y.z`.
    pub version: String,
    /// Release notes, Markdown; empty when the release has none.
    pub notes: String,
}

/// Why the updater did not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdaterError {
    /// This build has no updater: no key, or an unsupported system. Said
    /// once, as `unavailable`, never retried.
    #[error("{0}")]
    Unavailable(String),
    /// The network, the endpoint, the signature or the installer failed. The
    /// reason is shown as it is, and the next check starts again.
    #[error("{0}")]
    Failed(String),
}

/// How a download ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadOutcome {
    /// Downloaded, and its signature verified: ready to install.
    Done,
    /// Stopped by the cancellation; nothing is kept.
    Stopped,
}

/// The update mechanism of the build, behind the core (ADR-0066):
/// implemented by the shell around `tauri-plugin-updater`, faked in tests.
/// It holds what [`check`](Self::check) found until it is installed.
#[async_trait]
pub trait Updater: Send + Sync {
    /// The version that is running, `x.y.z`.
    fn current_version(&self) -> String;

    /// Asks the endpoints of `channel` whether a version newer than the
    /// running one is published; `None` when there is none. A beta build
    /// checks the beta releases first, then the stable ones.
    ///
    /// # Errors
    ///
    /// [`UpdaterError::Unavailable`] when this build cannot update itself,
    /// [`UpdaterError::Failed`] when no endpoint can be read.
    async fn check(&self, channel: UpdateChannel) -> Result<Option<AvailableUpdate>, UpdaterError>;

    /// Downloads the version [`check`](Self::check) found and verifies its
    /// signature; an invalid signature is an error and nothing is kept.
    /// Calls `progress` with the bytes received and the size, when known.
    /// When `cancel` fires, the download stops at once.
    ///
    /// # Errors
    ///
    /// [`UpdaterError::Failed`] when the download or the signature fails, or
    /// when no version was found first.
    async fn download(
        &self,
        progress: &(dyn Fn(u64, Option<u64>) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<DownloadOutcome, UpdaterError>;

    /// Installs the version downloaded, which runs at the next launch.
    /// Called between two turns only. On Windows the installer closes the
    /// application itself, so the call may not return.
    ///
    /// # Errors
    ///
    /// [`UpdaterError::Failed`] when nothing was downloaded, or the
    /// installer cannot start.
    async fn install(&self) -> Result<(), UpdaterError>;

    /// Starts Jarvis again, on the version installed, when the user asked
    /// for it. Apart from [`install`](Self::install), as it never returns on
    /// an application: the end of Jarvis waits for the install only.
    fn restart(&self);
}

/// What the previous run left for the first start of a new version: the
/// release notes of the version it downloaded, kept on disk until that
/// version runs. Blocking: an async caller runs it on the blocking
/// pool, never on an async thread or under a lock.
pub trait UpdateNotes: Send + Sync {
    /// Keeps the notes of `version`, which is about to be installed.
    ///
    /// # Errors
    ///
    /// The reason it could not be written; the update goes on without the
    /// notes.
    fn keep(&self, version: &str, notes: &str) -> Result<(), String>;

    /// The notes kept for `running`, the version that runs now, and forgets
    /// them; `None` when no update led to this start, or the notes are for
    /// another version.
    ///
    /// # Errors
    ///
    /// The reason the notes kept could not be read or forgotten: a stored
    /// value Jarvis cannot read is an error, never « no notes ».
    fn take(&self, running: &str) -> Result<Option<String>, String>;
}

#[cfg(test)]
mod tests {
    use super::{UpdateChannel, UpdateState, channel_named};

    #[test]
    fn the_compiled_channel_is_read_from_its_name() {
        assert_eq!(channel_named(None), UpdateChannel::Live);
        assert_eq!(channel_named(Some("live")), UpdateChannel::Live);
        assert_eq!(channel_named(Some("beta")), UpdateChannel::Beta);
    }

    #[test]
    #[should_panic(expected = "JARVIS_UPDATE_CHANNEL")]
    fn an_unknown_channel_name_stops_the_build() {
        let _: UpdateChannel = channel_named(Some("Beta"));
    }

    #[test]
    fn a_channel_is_live_or_beta_on_the_wire() {
        assert_eq!(
            serde_json::to_value(UpdateChannel::Live).unwrap(),
            serde_json::json!("live")
        );
        assert_eq!(
            serde_json::to_value(UpdateChannel::Beta).unwrap(),
            serde_json::json!("beta")
        );
    }

    #[test]
    fn an_unavailable_build_says_why() {
        assert_eq!(
            serde_json::to_value(UpdateState::Unavailable {
                reason: "no key".into()
            })
            .unwrap(),
            serde_json::json!({ "phase": "unavailable", "reason": "no key" })
        );
    }

    #[test]
    fn an_update_state_says_its_phase() {
        assert_eq!(
            serde_json::to_value(UpdateState::Downloading {
                version: "1.2.0".into(),
                done_bytes: crate::Bytes::new(1),
                total_bytes: None,
            })
            .unwrap(),
            serde_json::json!({
                "phase": "downloading",
                "version": "1.2.0",
                "doneBytes": 1,
                "totalBytes": null,
            })
        );
    }

    #[test]
    fn a_ready_state_carries_the_size_of_its_package() {
        assert_eq!(
            serde_json::to_value(UpdateState::Ready {
                version: "1.2.0".into(),
                notes: "Notes".into(),
                size_bytes: Some(crate::Bytes::new(84_000_000)),
            })
            .unwrap(),
            serde_json::json!({
                "phase": "ready",
                "version": "1.2.0",
                "notes": "Notes",
                "sizeBytes": 84_000_000,
            })
        );
    }
}
