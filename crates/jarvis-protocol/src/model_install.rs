//! The installation of the models Jarvis needs, at first start and when
//! `models.lock` changes (spec §6.6, §6.8): what the HUD's first
//! start screen shows (`models.state`), the commands that start, pause and
//! resume it (`models.download`, `models.pause`), and the port the core
//! downloads through ([`ModelStore`]).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use crate::voice::Lang;

/// What a model is for, as the first start screen lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModelPart {
    /// The language model (the GGUF of a profile).
    Language,
    /// The language model's vision projector (`mmproj`, EF-09).
    Vision,
    /// Listening: speech detection, wake word, speech recognition.
    Listening,
    /// A voice of speech synthesis, in one language.
    Voice,
    /// The search for the tools close to a request ([`TextEmbedder`](crate::TextEmbedder)).
    Tools,
}

/// One model to install, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelItem {
    /// The model's id in `models.lock`, also its folder.
    pub model_id: String,
    /// What it is for.
    pub part: ModelPart,
    /// The language of a voice; `None` for any other part.
    pub lang: Option<Lang>,
    /// Where it stands.
    pub status: ModelItemStatus,
    /// Bytes on disk: the whole size once ready, the bytes received so far
    /// (those an earlier run kept included) while it downloads.
    pub done_bytes: crate::Bytes,
    /// Its size, from `models.lock`.
    pub total_bytes: crate::Bytes,
}

/// Where one model stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ModelItemStatus {
    /// Not installed, not downloading yet (« En attente »).
    Waiting,
    /// Downloading, or unpacking once downloaded (« En cours »).
    Downloading,
    /// Installed and checked (« Prêt »).
    Ready,
    /// Its download failed (« Erreur »); `models.download` tries it again
    /// from the bytes kept.
    Failed {
        /// What went wrong, which the HUD says in the user's words; the
        /// reason itself is in the log.
        failure: ModelFailure,
    },
}

/// Why a model could not be installed, or the installed ones read: one kind
/// per thing the user can do about it. The reason in full goes to the log,
/// never to the HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModelFailure {
    /// The download server did not answer, refused, or the connection
    /// dropped.
    Server,
    /// A file arrived with the wrong size or content, or does not unpack.
    Damaged,
    /// The disk has not enough free space for the models.
    DiskFull,
    /// Another download runs in the same models folder.
    Busy,
    /// The models folder cannot be read or written.
    Folder,
    /// Anything else: the models list is invalid, the installation
    /// stopped unexpectedly.
    Other,
}

/// Where the installation as a whole stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InstallPhase {
    /// Reading what is already installed, at start.
    Checking,
    /// Downloading the models still missing, one at a time.
    Running,
    /// Paused by `models.pause`, or not started: `models.download` goes on.
    Paused,
    /// Every model is installed: Jarvis can start them.
    Ready,
    /// The run ended with at least one model failed, or the installed
    /// models could not be read; `models.download` tries again.
    Failed,
}

/// The installation of the models, whole: sent at each change
/// (`models.state`) and kept for `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelInstall {
    /// Where it stands.
    pub phase: InstallPhase,
    /// Each model Jarvis needs, in `models.lock`'s order.
    pub items: Vec<ModelItem>,
    /// Bytes on disk, every model counted.
    pub done_bytes: crate::Bytes,
    /// Size of every model.
    pub total_bytes: crate::Bytes,
    /// Time left at the speed of this run, while it runs and once it has
    /// measured one; `None` otherwise.
    pub remaining_ms: Option<crate::Millis>,
    /// Why the installed models could not be read, when `phase` is
    /// `failed` for that reason; a model's own failure is in its item.
    pub error: Option<ModelFailure>,
}

impl ModelInstall {
    /// The installation in `phase` with these items, its totals summed
    /// from them, no time left nor error yet.
    #[must_use]
    pub fn new(phase: InstallPhase, items: Vec<ModelItem>) -> Self {
        let mut install = Self {
            phase,
            items,
            done_bytes: crate::Bytes::new(0),
            total_bytes: crate::Bytes::new(0),
            remaining_ms: None,
            error: None,
        };
        install.recount();
        install
    }

    /// Sums the items' bytes into the whole's, after an item changed.
    pub fn recount(&mut self) {
        self.done_bytes = self.items.iter().map(|item| item.done_bytes).sum();
        self.total_bytes = self.items.iter().map(|item| item.total_bytes).sum();
    }
}

/// A model Jarvis needs, as the [`ModelStore`] finds it on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeededModel {
    /// Its id in `models.lock`.
    pub model_id: String,
    /// What it is for.
    pub part: ModelPart,
    /// The language of a voice.
    pub lang: Option<Lang>,
    /// Its size.
    pub size: crate::Bytes,
    /// Already installed, in the version `models.lock` names.
    pub installed: bool,
}

/// How [`ModelStore::install`] ended without error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallOutcome {
    /// Installed and checked.
    Installed,
    /// Stopped by its cancel token; the bytes received are kept, and the
    /// next call resumes from them.
    Stopped,
}

/// Errors of a [`ModelStore`]: its kind for the user, its reason for the
/// log. Never holds a secret: an address of `models.lock`, a path, a status.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct ModelStoreError {
    /// What the user can do about it.
    pub failure: ModelFailure,
    /// What went wrong, for the log.
    pub reason: String,
}

/// Where the installation of one model stands, as its store reports it.
/// Not on the wire: the core folds it into [`ModelInstall`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct InstallProgress {
    /// Bytes of the model on disk, the files a resume or an earlier run
    /// kept included.
    pub on_disk: crate::Bytes,
    /// Bytes received from the network by this call only: the speed and
    /// the time left are computed from them, never from what was on disk.
    pub received: crate::Bytes,
}

/// The models of `models.lock` that Jarvis needs, on disk (`<data>/models/`):
/// what the core's installation reads and downloads through. Implemented by
/// `jarvis-models`, wired by the shell.
#[async_trait]
pub trait ModelStore: Send + Sync {
    /// The models Jarvis needs, in `models.lock`'s order, each with whether
    /// it is installed. Reads only what proves a model installed (its size
    /// and a record of its checked SHA-256): never a whole file again, so a
    /// start or an update of Jarvis does not hash gigabytes.
    ///
    /// # Errors
    ///
    /// When the models folder cannot be read.
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError>;

    /// Downloads, checks and installs one model, resuming the bytes an
    /// earlier call kept. Calls `progress` with the bytes of the model on
    /// disk (once at the start of each file, with what was kept, then as
    /// they arrive) and the bytes this call received from the network.
    ///
    /// When `cancel` fires, the download stops at once and the call returns
    /// [`InstallOutcome::Stopped`]; an archive already downloaded is still
    /// unpacked first, so the call may end some seconds later.
    ///
    /// # Errors
    ///
    /// The download, the check or the disk failed. The call is not retried
    /// by itself: the user asks again.
    async fn install(
        &self,
        model_id: &str,
        progress: &(dyn Fn(InstallProgress) + Send + Sync),
        cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError>;
}

#[cfg(test)]
mod tests {
    use super::{
        InstallPhase, ModelFailure, ModelInstall, ModelItem, ModelItemStatus, ModelPart,
        ModelStoreError,
    };

    fn item(done_bytes: u64, total_bytes: u64) -> ModelItem {
        ModelItem {
            model_id: "model".into(),
            part: ModelPart::Listening,
            lang: None,
            status: ModelItemStatus::Downloading,
            done_bytes: crate::Bytes::new(done_bytes),
            total_bytes: crate::Bytes::new(total_bytes),
        }
    }

    #[test]
    fn an_install_sums_its_items() {
        let install = ModelInstall::new(InstallPhase::Running, vec![item(10, 40), item(5, 60)]);
        assert_eq!(install.phase, InstallPhase::Running);
        assert_eq!(install.done_bytes, crate::Bytes::new(15));
        assert_eq!(install.total_bytes, crate::Bytes::new(100));
        assert_eq!(install.remaining_ms, None);
        assert_eq!(install.error, None);
    }

    #[test]
    fn recount_follows_the_items_after_a_change() {
        let mut install = ModelInstall::new(InstallPhase::Running, vec![item(1, 2)]);
        install.items[0].done_bytes = crate::Bytes::new(2);
        install.items.push(item(3, 4));
        install.recount();
        assert_eq!(install.done_bytes, crate::Bytes::new(5));
        assert_eq!(install.total_bytes, crate::Bytes::new(6));
    }

    #[test]
    fn a_store_error_shows_its_reason() {
        let error = ModelStoreError {
            failure: ModelFailure::Server,
            reason: "HTTP status 404".into(),
        };
        assert_eq!(error.to_string(), "HTTP status 404");
    }
}
