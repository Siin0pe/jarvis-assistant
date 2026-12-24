//! Where the models live on a first launch: the folder shown and checked
//! before any download (ADR-0128, ADR-0129).

use serde::{Deserialize, Serialize};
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
    /// Bytes the first launch downloads for the active or proposed profile,
    /// listening and the voices; `None` when no profile is known yet.
    pub needed_bytes: Option<Bytes>,
    /// Another folder may still be chosen: nothing was downloaded yet.
    pub changeable: bool,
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
    /// `<choice>/models` when `choice` is already named `Jarvis`, `choice`
    /// itself when it is a `Jarvis/models`), records it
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
