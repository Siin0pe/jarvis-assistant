//! The context size the user chooses (« Contexte »): how many tokens of
//! conversation and documents the model holds at once.

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{CATALOGUE_CONTEXT, LARGE_CONTEXT};

/// The context the model is launched with (« Contexte »). It applies to the
/// models of the catalogue; another profile keeps its own `ctxSize`.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName,
)]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum ContextSize {
    /// 128k when the model and its context fit the graphics card, else 32k.
    #[default]
    #[serde(rename = "automatic")]
    Automatic,
    /// 32 768 tokens, the size the catalogue is sized for.
    #[serde(rename = "32k")]
    K32,
    /// 131 072 tokens.
    #[serde(rename = "128k")]
    K128,
    /// 262 144 tokens.
    #[serde(rename = "256k")]
    K256,
}

impl ContextSize {
    /// The tokens of a size chosen by hand, `None` for
    /// [`Automatic`](Self::Automatic).
    #[must_use]
    pub const fn tokens(self) -> Option<u32> {
        match self {
            Self::Automatic => None,
            Self::K32 => Some(CATALOGUE_CONTEXT),
            Self::K128 => Some(LARGE_CONTEXT),
            Self::K256 => Some(8 * CATALOGUE_CONTEXT),
        }
    }
}
