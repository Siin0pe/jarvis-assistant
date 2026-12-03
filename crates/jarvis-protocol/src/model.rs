//! Model server profiles and health (spec §6.3).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::ModelProfileId;

/// How to run the local model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ModelProfile {
    /// Identifier, for example `standard`.
    pub id: ModelProfileId,
    /// Name shown in the settings.
    pub label: String,
    /// GGUF model file.
    pub model_path: String,
    /// Vision projector file, if any.
    pub mmproj_path: Option<String>,
    /// Context size, in tokens.
    pub context_tokens: u32,
    /// Extra `llama-server` arguments.
    #[serde(default)]
    pub extra_args: Vec<String>,
}

/// Address of a running model server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Endpoint {
    /// Base URL, always on 127.0.0.1, for example `http://127.0.0.1:8080`.
    pub base_url: String,
}

/// State of the model server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum ModelHealth {
    /// Not running.
    Stopped,
    /// Loading the model.
    Starting,
    /// Answering requests.
    Ready,
    /// Running but failing health checks.
    Degraded {
        /// What is wrong.
        reason: String,
    },
    /// Crashed or could not start.
    Down {
        /// What is wrong.
        reason: String,
    },
}
