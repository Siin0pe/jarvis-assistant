//! Where the models live on disk: the folder shown at a first launch
//! (ADR-0129), the `ModelsRelocation` port the core drives to move them
//! (ADR-0128), the `modelsFolder.*` commands and their events.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Deserializer, Serialize};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use crate::units::Bytes;

/// Why a models folder picked for a first launch is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModelsFolderProblem {
    /// The folder is not an absolute path Jarvis can use.
    Invalid,
    /// The folder is inside Jarvis's data or installation folder.
    OwnFolder,
    /// Jarvis cannot write into the folder.
    NotWritable,
    /// The disk has less free space than the download needs.
    DiskFull,
    /// The choice cannot be recorded in `config.toml`.
    Unavailable,
}

/// Where the models go on a first launch and the space around them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelsFolderReport {
    /// The folder the models go to: `<data>/models/` or the chosen
    /// `modelsFolder`.
    pub folder: String,
    /// The disk's root that holds the folder, for example `C:\` or `/`.
    pub disk: String,
    /// Free bytes on the disk that holds the folder; `None` when unknown.
    pub free_bytes: Option<Bytes>,
    /// Bytes the first launch downloads for the active or proposed profile;
    /// `None` when no profile is known yet.
    pub needed_bytes: Option<Bytes>,
}

/// The models folder and its disk's free space, as the adapter reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsFolderPlace {
    /// The models folder in use.
    pub folder: String,
    /// The disk's root that holds it.
    pub disk: String,
    /// Free bytes on its disk; `None` when unknown.
    pub free_bytes: Option<u64>,
}

/// Where the models live at a first launch, implemented by the shell over
/// `config.toml` and the file system (ADR-0128, ADR-0129). Blocking: an
/// async caller runs it on a blocking thread.
pub trait ModelsLocation: Send + Sync {
    /// The models folder in use now and the free space of its disk.
    fn status(&self) -> ModelsFolderPlace;

    /// Checks `choice` as the folder to install models into at the first
    /// launch: it must be an existing folder, not inside Jarvis's data or
    /// installation folder, writable, with room for `needed_bytes` plus the
    /// downloads' reserve. Creates `<choice>/Jarvis/models` (or
    /// `<choice>/models` when `choice` is already named `Jarvis`), records it
    /// as `modelsFolder`, and answers the folder kept.
    ///
    /// # Errors
    ///
    /// The reason the choice is refused; nothing was recorded.
    fn choose(
        &self,
        choice: &str,
        needed_bytes: u64,
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem>;
}

/// A models folder the user chose (`modelsFolder`, ADR-0128): an absolute
/// path ending in `Jarvis/models`, `<chosen>/Jarvis/models`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsFolder(PathBuf);

impl ModelsFolder {
    /// Reads `text` as a models folder: an absolute path ending in
    /// `Jarvis/models`, with no `..`.
    ///
    /// # Errors
    ///
    /// An `invalid value` message naming the rule `text` breaks.
    pub fn parse(text: &str) -> std::result::Result<Self, &'static str> {
        let path = PathBuf::from(text);
        if !path.is_absolute() {
            return Err("invalid value: modelsFolder must be an absolute path");
        }
        if path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err("invalid value: modelsFolder must not contain `..`");
        }
        let mut parts = path.components().rev();
        let ends = matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(models)), Some(Component::Normal(jarvis)))
                if models.to_string_lossy().eq_ignore_ascii_case("models")
                    && jarvis.to_string_lossy().eq_ignore_ascii_case("jarvis")
        );
        if !ends {
            return Err("invalid value: modelsFolder must end in Jarvis/models");
        }
        Ok(Self(path))
    }

    /// The folder the models go to when the user chooses `chosen`: the
    /// chosen folder itself when it already names Jarvis's models folder,
    /// `<chosen>/models` when it is named `Jarvis`, else
    /// `<chosen>/Jarvis/models` (ADR-0128).
    ///
    /// # Errors
    ///
    /// An `invalid value` message when `chosen` is relative, holds `..` or
    /// cannot become a models folder.
    pub fn for_chosen(chosen: &str) -> std::result::Result<Self, &'static str> {
        if let Ok(folder) = Self::parse(chosen) {
            return Ok(folder);
        }
        let path = Path::new(chosen);
        if chosen.is_empty() || !path.is_absolute() {
            return Err("invalid value: a chosen folder must be an absolute path");
        }
        if path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err("invalid value: a chosen folder must not contain `..`");
        }
        let named_jarvis = matches!(
            path.components().next_back(),
            Some(Component::Normal(name)) if name.to_string_lossy().eq_ignore_ascii_case("jarvis")
        );
        let folder = if named_jarvis {
            path.join("models")
        } else {
            path.join("Jarvis").join("models")
        };
        Self::parse(folder.to_string_lossy().as_ref())
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The path as text with this system's separator, as the Windows
    /// uninstaller reads it (`\` on Windows).
    #[must_use]
    pub fn text(&self) -> String {
        path_text(&self.0)
    }
}

impl Serialize for ModelsFolder {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for ModelsFolder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(<D::Error as serde::de::Error>::custom)
    }
}

/// An absolute path ending in `models`, without `..`, stored in
/// `config.toml` as the models folder a move left (`previousModelsFolder`,
/// ADR-0128). Unlike [`ModelsFolder`], it keeps the default
/// `<data>/models/` whatever the data folder is named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsPath(PathBuf);

impl ModelsPath {
    /// Reads `text` as an absolute path ending in `models`, without `..`.
    ///
    /// # Errors
    ///
    /// An `invalid value` message naming the rule `text` breaks.
    pub fn parse(text: &str) -> std::result::Result<Self, &'static str> {
        let path = PathBuf::from(text);
        if text.is_empty() || !path.is_absolute() {
            return Err("invalid value: previousModelsFolder must be an absolute path");
        }
        if path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err("invalid value: previousModelsFolder must not contain `..`");
        }
        let ends_models = matches!(
            path.components().next_back(),
            Some(Component::Normal(name)) if name.to_string_lossy().eq_ignore_ascii_case("models")
        );
        if !ends_models {
            return Err("invalid value: previousModelsFolder must end in models");
        }
        Ok(Self(path))
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The path as text with this system's separator.
    #[must_use]
    pub fn text(&self) -> String {
        path_text(&self.0)
    }
}

impl Serialize for ModelsPath {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for ModelsPath {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(<D::Error as serde::de::Error>::custom)
    }
}

/// A path as text with this system's separator, as the Windows uninstaller
/// reads it (`\` on Windows).
fn path_text(path: &Path) -> String {
    let mut text = String::new();
    for part in path.components() {
        match part {
            Component::Prefix(prefix) => {
                text.push_str(&prefix.as_os_str().to_string_lossy());
            }
            Component::RootDir => {
                if !text.ends_with(std::path::MAIN_SEPARATOR) {
                    text.push(std::path::MAIN_SEPARATOR);
                }
            }
            Component::Normal(name) => {
                if !text.is_empty() && !text.ends_with(std::path::MAIN_SEPARATOR) {
                    text.push(std::path::MAIN_SEPARATOR);
                }
                text.push_str(&name.to_string_lossy());
            }
            Component::CurDir | Component::ParentDir => {}
        }
    }
    text
}

/// Why the models folder cannot be read or moved: one kind per thing the
/// user can do about it. The reason in full goes to the log, never the HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModelsFolderFailure {
    /// Another move runs, or another process holds the models folder's lock.
    Busy,
    /// The chosen folder is relative, holds `..` or is not a folder.
    Invalid,
    /// The destination is the models folder already in use.
    Current,
    /// The destination is inside Jarvis's data or installation folder, or
    /// inside the current models folder.
    Protected,
    /// Jarvis cannot write into the destination.
    ReadOnly,
    /// The disk has not enough free space for the models and the reserve.
    DiskFull,
    /// The destination holds a different file of the same name, or a link.
    Conflict,
    /// A symbolic link sits in the source or the destination.
    Symlink,
    /// The copy did not match the source's SHA-256.
    Verify,
    /// `config.toml` could not record the move; the current folder stays.
    Store,
    /// The folder cannot be read or written.
    Folder,
    /// Anything else; the reason is in the log.
    Other,
}

/// A refused models folder operation, with its kind for the HUD and its
/// reason for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct ModelsFolderError {
    /// What the user can do about it.
    pub failure: ModelsFolderFailure,
    /// What went wrong, for the log.
    pub reason: String,
}

impl ModelsFolderError {
    /// An error of `failure` whose reason is `reason`.
    #[must_use]
    pub fn new(failure: ModelsFolderFailure, reason: impl Into<String>) -> Self {
        Self {
            failure,
            reason: reason.into(),
        }
    }
}

/// The models folder in use: its path, bytes on disk, free space and
/// whether the folder is present (a chosen disk may be absent).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelsFolderInfo {
    /// The folder the models live in now.
    pub folder: String,
    /// Bytes the folder holds.
    pub size_bytes: Bytes,
    /// Free bytes on the disk holding it, when the system reports them.
    pub free_bytes: Option<Bytes>,
    /// Whether the folder is there. A missing chosen disk leaves this
    /// `false` and Jarvis starts without creating it.
    pub present: bool,
}

/// What a destination can take, as `modelsFolder.check` answers before a
/// move and `modelsFolder.move` refuses with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelsFolderDestination {
    /// The folder the models would move into.
    pub folder: String,
    /// Bytes the move would copy (the source folder's size).
    pub needed_bytes: Bytes,
    /// Free bytes on the destination's disk, when known.
    pub free_bytes: Option<Bytes>,
    /// Why the destination is refused, when it is; `None` when it can take
    /// the models.
    pub failure: Option<ModelsFolderFailure>,
}

/// The move in progress or the one that ended last (`modelsFolder.state`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "phase",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ModelsFolderMove {
    /// Nothing is moving.
    Idle,
    /// Copying and verifying the files into `destination`.
    Moving {
        /// The folder the models go to.
        destination: String,
        /// Bytes copied or already identical in the destination.
        done_bytes: Bytes,
        /// Bytes the move has to cover.
        total_bytes: Bytes,
    },
    /// Every copy is verified and `config.toml` is written: Jarvis
    /// restarts on the new folder.
    Restarting {
        /// The folder the models went to.
        destination: String,
    },
    /// Stopped by `modelsFolder.cancel`; the current folder stays in use.
    Cancelled,
    /// The move failed; the current folder stays in use.
    Failed {
        /// What the user can do about it.
        failure: ModelsFolderFailure,
    },
}

/// Where the models folder and its move stand: the value of
/// `modelsFolder.state` and part of `modelsFolder.check`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelsFolderState {
    /// The folder in use.
    pub folder: ModelsFolderInfo,
    /// The move under way or the last one.
    pub moving: ModelsFolderMove,
}

/// Answer to `modelsFolder.check`: where the folder stands and, when a
/// chosen folder was asked, what moving there would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelsFolderCheck {
    /// The current folder and the move's state.
    pub state: ModelsFolderState,
    /// The destination checked, when `folder` was given.
    pub destination: Option<ModelsFolderDestination>,
}

/// Bytes copied or verified so far during a move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelsFolderProgress {
    /// Bytes copied or already identical in the destination.
    pub done_bytes: Bytes,
    /// Bytes the move has to cover.
    pub total_bytes: Bytes,
}

/// How [`ModelsRelocation::copy`] ended without an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelsFolderCopy {
    /// Every file is in place and verified. `copied` is `false` when the
    /// source folder was absent (its disk gone) and there was nothing to
    /// copy.
    Moved {
        /// The folder the models are in now.
        folder: String,
        /// Whether files were copied from the current folder.
        copied: bool,
    },
    /// `modelsFolder.cancel` stopped the copy; the current folder stays.
    Cancelled,
}

/// The models folder on disk for a move: its size and free space, checking a
/// destination, copying and verifying every file into it, and deleting the
/// files a move left behind at the next start (ADR-0128). Implemented by
/// `jarvis-models`; the core holds the move's rules and state.
#[async_trait]
pub trait ModelsRelocation: Send + Sync {
    /// The current models folder: its path, bytes, disk free space and
    /// whether it is present.
    ///
    /// # Errors
    ///
    /// [`ModelsFolderFailure::Folder`] when the folder exists but cannot be
    /// read.
    async fn info(&self) -> Result<ModelsFolderInfo, ModelsFolderError>;

    /// Checks moving the models into `chosen` (a folder the user chose) or
    /// into the default folder when `None`, without creating the
    /// destination or copying a model file. A refusal is in
    /// [`ModelsFolderDestination::failure`].
    async fn check(&self, chosen: Option<&str>) -> ModelsFolderDestination;

    /// Copies and verifies the current models folder into `chosen` (or the
    /// default folder), reporting progress, stopping when `cancel` fires.
    /// The current folder stays intact; its lock is held for the whole
    /// copy, and `jarvis-models` running there is refused as
    /// [`ModelsFolderFailure::Busy`].
    ///
    /// # Errors
    ///
    /// The disk, space, permission, conflict or verification failure.
    async fn copy(
        &self,
        chosen: Option<&str>,
        progress: Arc<dyn Fn(ModelsFolderProgress) + Send + Sync>,
        cancel: CancellationToken,
    ) -> Result<ModelsFolderCopy, ModelsFolderError>;

    /// At the next start, deletes from `previous` the files present and
    /// identical in the current folder, then the empty folders; other
    /// files and folders stay.
    ///
    /// # Errors
    ///
    /// [`ModelsFolderFailure::Folder`] when `previous` is absent or cannot
    /// be read or cleaned; the caller keeps the key to try again.
    async fn cleanup(&self, previous: &str) -> Result<(), ModelsFolderError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_folder_gets_jarvis_models_below_it() {
        let base = std::env::temp_dir().join("jarvis-515-chosen");
        let chosen = base.join("disk");
        let folder = ModelsFolder::for_chosen(chosen.to_str().unwrap()).unwrap();
        assert_eq!(folder.path(), chosen.join("Jarvis").join("models"));

        let jarvis = base.join("Jarvis");
        let folder = ModelsFolder::for_chosen(jarvis.to_str().unwrap()).unwrap();
        assert_eq!(folder.path(), jarvis.join("models"));

        let models = jarvis.join("models");
        let folder = ModelsFolder::for_chosen(models.to_str().unwrap()).unwrap();
        assert_eq!(folder.path(), models);
    }

    #[test]
    fn a_relative_or_parent_chosen_folder_is_refused() {
        for bad in ["", "models", "a/../Jarvis/models"] {
            assert!(ModelsFolder::for_chosen(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn a_previous_folder_is_absolute_without_parent_and_ends_in_models() {
        let base = std::env::temp_dir().join("jarvis-515-path");
        let parent = base.join("a").join("..").join("models");
        let other = base.join("old");
        for bad in [
            String::new(),
            "models".to_owned(),
            parent.to_string_lossy().into_owned(),
            other.to_string_lossy().into_owned(),
        ] {
            assert!(ModelsPath::parse(&bad).is_err(), "{bad:?} accepted");
        }
        for good in [
            base.join("models"),
            base.join("Jarvis").join("models"),
            base.join("MODELS"),
        ] {
            assert!(
                ModelsPath::parse(good.to_str().unwrap()).is_ok(),
                "{good:?} refused"
            );
        }
    }
}
