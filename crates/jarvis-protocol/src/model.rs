//! Model profiles and server health (spec §6.3).

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::ModelProfileId;

/// Where a [`ModelProfile`]'s model files come from.
///
/// The three origins are mutually exclusive, so a catalogue profile cannot
/// carry a brought path and a brought file cannot name a `models.lock` id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ProfileOrigin {
    /// Installed from the catalogue (`models.lock`): its files are read from
    /// `<data>/models/<id>/` (ADR-0243).
    Catalogue {
        /// The `models.lock` id of the language model.
        model_id: String,
        /// The `models.lock` id of the vision projector, when it has its own
        /// entry; `None` reads it from `model_id`'s folder.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        mmproj_id: Option<String>,
    },
    /// A GGUF file the user brought (`profile.add`): read at its absolute path
    /// on disk, never copied.
    Brought {
        /// Absolute path to the GGUF file on the user's disk.
        model_path: String,
    },
    /// A profile written by hand in `config.toml`: its files are read from
    /// `<data>/models/`.
    Manual,
}

impl ProfileOrigin {
    /// Whether this profile comes from the catalogue (`models.lock`).
    #[must_use]
    pub const fn is_catalogue(&self) -> bool {
        matches!(self, Self::Catalogue { .. })
    }

    /// The `models.lock` ids this profile names: its language model and, when
    /// it has its own entry, its vision projector. Empty for brought and
    /// manual profiles.
    #[must_use]
    pub fn catalogue_ids(&self) -> Option<(&str, Option<&str>)> {
        match self {
            Self::Catalogue {
                model_id,
                mmproj_id,
            } => Some((model_id.as_str(), mmproj_id.as_deref())),
            Self::Brought { .. } | Self::Manual => None,
        }
    }

    /// The absolute path of a GGUF file the user brought, if this profile is
    /// [`ProfileOrigin::Brought`].
    #[must_use]
    pub fn brought_path(&self) -> Option<&str> {
        match self {
            Self::Brought { model_path } => Some(model_path.as_str()),
            Self::Catalogue { .. } | Self::Manual => None,
        }
    }
}

/// One rung of the language model catalogue the onboarding proposes from
/// ([ADR-0243]): a profile and the size of the card it is for.
///
/// The catalogue chose each tier's model to fit a card of this size at a
/// 32k context with vision; the memory left is its margin for the desktop.
/// The rungs are read from `models.lock`, never written in the journey's
/// code; a tier whose entries the manifest lacks is not proposed.
///
/// [ADR-0243]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0243-models.md
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueTier {
    /// The profile of the tier, `4gb` to `32gb`.
    pub profile: ModelProfileId,
    /// The size of the card the tier is for, in GiB: 4, 8, 12, 16 or 32.
    pub size_gib: crate::Gib,
}

/// What a model of the catalogue does best. The journey's « Le modèle » step names each
/// one in the HUD's text module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ModelStrength {
    /// The best tool use of the small models (Qwen3.5-4B).
    ToolUse,
    /// Speed and quality balanced, vision included (Qwen3.5-9B `Q4_K_M`).
    Balanced,
    /// The same model at a higher precision, vision included (Qwen3.5-9B
    /// `Q8_0`).
    Precision,
    /// The largest dense model that fits a 16 GB card (Qwen3.8-27B at 3
    /// bits).
    LargeDense,
    /// The most capable model of the catalogue (Qwen4-35B-A3B).
    MostCapable,
    /// A newer and faster model for a 16 GB card: Qwen4-35B-A3B at 3.25
    /// bits, ISTA-DASLab's GSQ-RCO `IQ3_XXS`, about 3 B parameters active a
    /// token where the 27B is dense.
    FastLarge,
    /// A 30B dense multimodal alternative beside Qwen4-35B-A3B:
    /// Muse-Glimmer-1.5-30B `Q4_K_M` with its `Q8_0` vision projector
    /// (ADR-0242).
    DenseCapable,
}

/// One language model the journey offers: its profile, its name,
/// what it costs to download, what it uses of the video memory and what it
/// does best.
///
/// The core builds these from the catalogue; the step draws them. `fits` is
/// what the core judged for the card it found: a model larger than the card
/// stays visible with the reason it does not fit, and cannot be chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CatalogueModel {
    /// The profile the choice selects.
    pub profile: ModelProfileId,
    /// The model's name, as the research note gives it, for example
    /// `Qwen3.5-9B`.
    pub name: String,
    /// The bytes to download: the model and its vision projector.
    pub download_bytes: crate::Bytes,
    /// The video memory the model uses at a 32k context with vision, in
    /// MiB, as the research note estimates it.
    pub vram_mib: crate::Mib,
    /// The video memory each token of context takes beyond `vramMib`'s 32k
    /// (the KV cache in `q8_0`), computed from the model file's header.
    pub context_bytes_per_token: crate::Bytes,
    /// The size of the card the tier is for, in GiB.
    pub card_gib: crate::Gib,
    /// What the model does best.
    pub strength: ModelStrength,
    /// The model fits the card the core found. A card below the smallest
    /// tier still fits its proposed model, which then runs partly on the
    /// processor.
    pub fits: bool,
    /// The models' disk has room for it, with what else a first launch
    /// still downloads.
    pub fits_disk: bool,
}

/// A model profile, from `[[profiles]]` in `config.toml`. Fields are
/// `camelCase` in TOML and JSON alike, like the rest of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelProfile {
    /// Name, also its identifier.
    pub name: ModelProfileId,
    /// Where its model files come from (catalogue, brought file or manual).
    pub origin: ProfileOrigin,
    /// OpenAI-compatible base URL, on 127.0.0.1.
    pub base_url: String,
    /// Model served, for example a GGUF file name.
    pub model: String,
    /// Vision projector file, when the model has one (EF-09).
    pub mmproj: Option<String>,
    /// Context size, in tokens: 32 768 for the catalogue profiles until a
    /// launch gives the one « Contexte » chooses.
    pub ctx_size: u32,
    /// Always `true` in lot 1: no online model.
    pub local: bool,
}

/// The model profiles as saved (`config.toml`, §6.6), read once at start
/// and given to the core's `ProfileManager`; a switch is recorded through a
/// [`ProfileStore`](crate::ProfileStore). Not sent to the HUD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedProfiles {
    /// Every profile, in the file's order.
    pub profiles: Vec<ModelProfile>,
    /// The profile chosen last (`profile.select`); `None` uses the first.
    pub active: Option<ModelProfileId>,
}

/// The name of the profile a GGUF file the user brought is recorded as
/// (`profile.add`). One such file at a time: bringing another
/// replaces it.
pub const CUSTOM_PROFILE: &str = "custom";

/// The address of the local model server: llama-server's default port, on
/// the loopback. Every profile of the catalogue and a brought model use it.
pub const LOCAL_MODEL_SERVER: &str = "http://127.0.0.1:8080";

/// The context, in tokens, every profile of the catalogue and a brought
/// model are sized for (spec §6.3).
pub const CATALOGUE_CONTEXT: u32 = 32_768;

/// The « 128k » of the context setting, which Automatic takes when the card
/// holds it (ADR-0242).
pub const LARGE_CONTEXT: u32 = 4 * CATALOGUE_CONTEXT;

impl ModelProfile {
    /// The profile of a GGUF file the user brought, at an
    /// absolute path on their disk: read where it is, never copied, with
    /// the local server address and the 32k context of the catalogue.
    #[must_use]
    pub fn custom(path: &str) -> Self {
        // Copies, here and below: the profile owns its name and its path.
        let model = std::path::Path::new(path).file_name().map_or_else(
            || path.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        Self {
            name: ModelProfileId::new(CUSTOM_PROFILE),
            origin: ProfileOrigin::Brought {
                model_path: path.to_owned(),
            },
            base_url: LOCAL_MODEL_SERVER.to_owned(),
            model,
            mmproj: None,
            ctx_size: CATALOGUE_CONTEXT,
            local: true,
        }
    }
}

/// State of the model server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, WireName)]
// `kind()`: the state's name as serialized, without its fields, for a log or
// a one-line display, read from the serde attributes.
#[wire_name(get = "kind")]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum ModelHealth {
    /// Not running.
    Stopped,
    /// Downloading the model files (`models.lock`, first start or a new
    /// profile): the model is unavailable meanwhile.
    Downloading {
        /// The file.
        file: String,
        /// Bytes downloaded.
        done_bytes: crate::Bytes,
        /// Size, when known.
        total_bytes: Option<crate::Bytes>,
    },
    /// Loading the model.
    Starting,
    /// `/health` answers.
    Ready,
    /// Running but failing health checks.
    Degraded {
        /// What is wrong.
        reason: String,
    },
    /// Crashed or could not start; the core restarts it (ENF-05).
    Down {
        /// What is wrong.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::{ModelHealth, ProfileOrigin};

    #[test]
    fn the_kind_of_a_model_health_is_its_serialized_state() {
        let all = [
            ModelHealth::Stopped,
            ModelHealth::Downloading {
                file: "m.gguf".into(),
                done_bytes: crate::Bytes::new(1),
                total_bytes: None,
            },
            ModelHealth::Starting,
            ModelHealth::Ready,
            ModelHealth::Degraded {
                reason: "slow".into(),
            },
            ModelHealth::Down {
                reason: "crashed".into(),
            },
        ];
        for health in all {
            let wire = serde_json::to_value(&health).unwrap();
            assert_eq!(wire["state"], health.kind());
        }
    }

    #[test]
    fn a_profile_origin_round_trips_and_refuses_unknown_fields() {
        let catalogue = ProfileOrigin::Catalogue {
            model_id: "qwen3.5-9b-q4-k-m".into(),
            mmproj_id: Some("qwen3.5-9b-mmproj".into()),
        };
        assert_eq!(
            serde_json::to_value(&catalogue).unwrap(),
            serde_json::json!({
                "kind": "catalogue",
                "modelId": "qwen3.5-9b-q4-k-m",
                "mmprojId": "qwen3.5-9b-mmproj",
            })
        );
        assert_eq!(
            serde_json::from_value::<ProfileOrigin>(serde_json::json!({
                "kind": "catalogue",
                "modelId": "qwen3.5-9b-q4-k-m",
            }))
            .unwrap(),
            ProfileOrigin::Catalogue {
                model_id: "qwen3.5-9b-q4-k-m".into(),
                mmproj_id: None,
            }
        );
        assert_eq!(
            serde_json::to_value(ProfileOrigin::Brought {
                model_path: "/models/a.gguf".into(),
            })
            .unwrap(),
            serde_json::json!({ "kind": "brought", "modelPath": "/models/a.gguf" })
        );
        assert_eq!(
            serde_json::to_value(ProfileOrigin::Manual).unwrap(),
            serde_json::json!({ "kind": "manual" })
        );
        assert!(
            serde_json::from_value::<ProfileOrigin>(serde_json::json!({
                "kind": "brought",
                "modelPath": "/models/a.gguf",
                "modelId": "mixed",
            }))
            .is_err()
        );
    }

    #[test]
    fn a_model_health_says_where_it_stands() {
        assert_eq!(
            serde_json::to_value(ModelHealth::Downloading {
                file: "m.gguf".into(),
                done_bytes: crate::Bytes::new(3),
                total_bytes: Some(crate::Bytes::new(9)),
            })
            .unwrap(),
            serde_json::json!({
                "state": "downloading",
                "file": "m.gguf",
                "doneBytes": 3,
                "totalBytes": 9,
            })
        );
        assert_eq!(
            serde_json::to_value(ModelHealth::Down {
                reason: "crash".into()
            })
            .unwrap(),
            serde_json::json!({ "state": "down", "reason": "crash" })
        );
    }
}
