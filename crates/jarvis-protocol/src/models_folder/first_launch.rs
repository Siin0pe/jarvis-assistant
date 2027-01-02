//! Where the models live on a first launch: the folder shown and checked
//! before any download (ADR-0243).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::units::Bytes;
use crate::{ModelProfileId, RecognitionModel};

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
    /// Bytes the first launch downloads there for the active or proposed
    /// profile, listening and the voices, less the models the folder already
    /// holds; `None` when no profile is known yet.
    pub needed_bytes: Option<Bytes>,
    /// Another folder may still be chosen: nothing was downloaded yet.
    pub changeable: bool,
    /// The disk has no room for the model the card proposes, and a lighter
    /// one is proposed instead: `needed_bytes` is that one's.
    pub lighter_model: bool,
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
    /// Bytes the downloads leave free on the disk.
    pub reserve_bytes: u64,
    /// What it does not hold yet.
    pub missing: MissingModels,
}

impl ModelsFolderPlace {
    /// Whether the disk has room for what `wanted` still misses there, plus
    /// the reserve. An unknown size or free space refuses nothing: each
    /// download checks its own.
    #[must_use]
    pub fn has_room(&self, wanted: &WantedModels) -> bool {
        match (self.free_bytes, self.missing.needed(wanted)) {
            (Some(free), Some(needed)) => {
                needed == 0 || free >= needed.saturating_add(self.reserve_bytes)
            }
            _ => true,
        }
    }
}

/// The models a first launch chooses among those of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WantedModels {
    /// The active or proposed profile; `None` when none is known yet.
    pub profile: Option<ModelProfileId>,
    /// The speech recognition model, beside the light one.
    pub recognition: RecognitionModel,
}

/// The bytes of the models a folder does not hold yet, for what a first
/// launch downloads: a model already installed there counts for nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MissingModels {
    /// What every first launch downloads: listening, with the light
    /// recognition model, the voices and the tools' search.
    pub common: u64,
    /// Each recognition model that adds to the light one.
    pub recognition: Vec<(RecognitionModel, u64)>,
    /// Each profile of the catalogue: its language model and its vision
    /// projector.
    pub profiles: Vec<(ModelProfileId, u64)>,
}

impl MissingModels {
    /// The bytes a first launch downloads for `wanted` and what every one
    /// does; `None` when the profile is unknown.
    #[must_use]
    pub fn needed(&self, wanted: &WantedModels) -> Option<u64> {
        let profile = wanted.profile.as_ref()?;
        let (_, language) = self.profiles.iter().find(|(name, _)| name == profile)?;
        let recognition = self
            .recognition
            .iter()
            .find(|(model, _)| *model == wanted.recognition)
            .map_or(0, |(_, bytes)| *bytes);
        Some(
            language
                .saturating_add(self.common)
                .saturating_add(recognition),
        )
    }
}

/// Where the models live at a first launch, implemented by the shell over
/// `config.toml` and the file system (ADR-0243). Blocking: an
/// async caller runs it on a blocking thread.
pub trait ModelsLocation: Send + Sync {
    /// The models folder in use now, the free space of its disk and what it
    /// does not hold yet.
    fn status(&self) -> ModelsFolderPlace;

    /// Checks `choice` as the folder to install models into at the first
    /// launch: it must be an existing folder, not inside Jarvis's data or
    /// installation folder, writable, with room for one of
    /// `acceptable` ([`ModelsFolderPlace::has_room`]).
    /// Creates `<choice>/Jarvis/models` (or `<choice>/models` when `choice`
    /// is already named `Jarvis`, `choice` itself when it is a
    /// `Jarvis/models`), records it as `modelsFolder`, and answers the folder
    /// kept.
    ///
    /// # Errors
    ///
    /// The reason the choice is refused; nothing was recorded.
    fn choose(
        &self,
        choice: &str,
        acceptable: &[WantedModels],
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem>;
}

#[cfg(test)]
mod tests {
    use super::{MissingModels, ModelProfileId, ModelsFolderPlace, RecognitionModel, WantedModels};

    fn wanted(profile: &str, recognition: RecognitionModel) -> WantedModels {
        WantedModels {
            profile: Some(ModelProfileId::new(profile)),
            recognition,
        }
    }

    fn missing(language: u64) -> MissingModels {
        MissingModels {
            common: 1_000,
            recognition: vec![(RecognitionModel::Medium, 50)],
            profiles: vec![(ModelProfileId::new("8gb"), language)],
        }
    }

    #[test]
    fn the_needed_bytes_are_the_profile_s_the_speech_s_and_the_recognizer_s() {
        let missing = missing(6_000);
        let light = RecognitionModel::Light;
        assert_eq!(missing.needed(&wanted("8gb", light)), Some(7_000));
        assert_eq!(
            missing.needed(&wanted("8gb", RecognitionModel::Medium)),
            Some(7_050)
        );
        assert_eq!(missing.needed(&wanted("other", light)), None);
        assert_eq!(missing.needed(&WantedModels::default()), None);
    }

    #[test]
    fn a_disk_has_room_for_what_is_missing_and_the_reserve() {
        let wanted = wanted("8gb", RecognitionModel::Light);
        let place = |free_bytes, missing| ModelsFolderPlace {
            folder: "/data/Jarvis/models".to_owned(),
            disk: "/".to_owned(),
            free_bytes,
            reserve_bytes: 100,
            missing,
        };
        assert!(place(Some(7_100), missing(6_000)).has_room(&wanted));
        assert!(!place(Some(7_099), missing(6_000)).has_room(&wanted));
        assert!(place(None, missing(6_000)).has_room(&wanted), "unknown");
        let nothing = MissingModels {
            common: 0,
            ..missing(0)
        };
        assert!(place(Some(0), nothing).has_room(&wanted), "all installed");
    }
}
