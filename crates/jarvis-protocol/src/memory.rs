//! Long-term local memory (EF-29).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{MemoryId, SessionId};

/// What a memory item records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MemoryKind {
    /// A preference of the user.
    Preference,
    /// A past request worth recalling.
    Request,
}

/// One remembered item, shown and erasable in the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MemoryItem {
    /// Identifier.
    pub id: MemoryId,
    /// What it records.
    pub kind: MemoryKind,
    /// The content, in plain text.
    pub content: String,
    /// The session it was extracted from.
    pub source_session: Option<SessionId>,
    /// Creation, in milliseconds since the Unix epoch.
    pub created_at_ms: u64,
}
