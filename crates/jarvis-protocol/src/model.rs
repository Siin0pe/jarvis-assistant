//! Model profiles and server health (spec §6.3).

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::ModelProfileId;

/// Which kind of local model a profile runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProfileKind {
    /// Qwen3.8-27B, the default.
    Standard,
    /// A smaller model for GPUs under 16 GB.
    Light,
}

/// One rung of the language model catalogue the onboarding proposes from
/// ([ADR-0071]): a profile and the size of the card it is for.
///
/// The catalogue chose each tier's model to fit a card of this size at a
/// 32k context with vision; the memory left is its margin for the desktop.
/// The rungs are read from `models.lock`, never written in the journey's
/// code; a tier whose entries the manifest lacks is not proposed.
///
/// [ADR-0071]: https://github.com/Siin0pe/jarvis-assistant/blob/main/docs/decisions/ADR-0071-language-model-installed-at-first-start.md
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
    /// token where the 27B is dense (ADR-0087).
    FastLarge,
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
    /// The size of the card the tier is for, in GiB.
    pub card_gib: crate::Gib,
    /// What the model does best.
    pub strength: ModelStrength,
    /// The model fits the card the core found. A card below the smallest
    /// tier still fits its proposed model, which then runs partly on the
    /// processor.
    pub fits: bool,
}

/// A model profile, from `[[profiles]]` in `config.toml`. Fields are
/// `camelCase` in TOML and JSON alike, like the rest of `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelProfile {
    /// Name, also its identifier.
    pub name: ModelProfileId,
    /// Standard or light.
    pub kind: ProfileKind,
    /// OpenAI-compatible base URL, on 127.0.0.1.
    pub base_url: String,
    /// Model served, for example a GGUF file name.
    pub model: String,
    /// Vision projector file, when the model has one (EF-09).
    pub mmproj: Option<String>,
    /// The `models.lock` id the application installed `model` as: the file
    /// is read from `<data>/models/<id>/`. `None` reads it from
    /// `<data>/models/`, where a hand-placed file is (ADR-0071).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub model_id: Option<String>,
    /// The `models.lock` id of the vision projector, read from
    /// `<data>/models/<id>/`. `None` reads it from `model_id`'s folder, or
    /// from `<data>/models/` when that is `None` too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mmproj_id: Option<String>,
    /// The GGUF file the user brought, as an absolute path on
    /// their disk: it is read where it is, never copied, and takes the place
    /// of `model` and `model_id`. `None` reads `model` as before.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub model_path: Option<String>,
    /// Context size, in tokens (32 768 for the standard profile).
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

impl ModelProfile {
    /// The profile of a GGUF file the user brought, at an
    /// absolute path on their disk: read where it is, never copied, with
    /// the local server address and the 32k context of the catalogue.
    #[must_use]
    pub fn custom(path: &str) -> Self {
        let model = std::path::Path::new(path).file_name().map_or_else(
            || path.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        Self {
            name: ModelProfileId::new(CUSTOM_PROFILE),
            kind: ProfileKind::Standard,
            base_url: LOCAL_MODEL_SERVER.to_owned(),
            model,
            mmproj: None,
            model_id: None,
            mmproj_id: None,
            model_path: Some(path.to_owned()),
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
    use super::*;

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
