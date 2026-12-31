//! The neutral effect a tool declares (ADR-0116) and the other values its
//! manifest carries: a leaf the manifest and the parsed rules both import.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

/// When a tool's declared effect asks the user before it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum ToolAsk {
    /// Never asks by default: « Toujours » unless a rule says otherwise.
    Never,
    /// Asks by default: « Demander », and the user may set « Toujours ».
    Default,
    /// Asks every time, whatever the rules allow, and offers no « Toujours ».
    EachTime,
}

/// What a tool does, declared in neutral terms: whether it changes something,
/// whether that change is reversible, whether it leaves the computer, and when
/// it asks. An absent or unreadable effect reads as the most cautious one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, TS)]
#[ts(export)]
pub struct ToolEffect {
    /// It changes something; `false` is a read.
    pub changes: bool,
    /// Its change can be taken back.
    pub reversible: bool,
    /// It sends or reaches something off the computer.
    pub leaves: bool,
    /// When it asks before it runs.
    pub ask: ToolAsk,
}

impl ToolEffect {
    /// The most cautious effect: a change that cannot be taken back, leaves
    /// the computer and asks each time. A declaration absent or unreadable
    /// reads as this one.
    #[must_use]
    pub const fn cautious() -> Self {
        Self {
            changes: true,
            reversible: false,
            leaves: true,
            ask: ToolAsk::EachTime,
        }
    }

    /// Whether it deletes something, for a filled folder and a spoken
    /// « oui, supprime-le »: a local change that cannot be taken back and asks.
    #[must_use]
    pub const fn deletes(self) -> bool {
        self.changes && !self.reversible && !self.leaves && !matches!(self.ask, ToolAsk::Never)
    }
}

impl Default for ToolEffect {
    fn default() -> Self {
        Self::cautious()
    }
}

impl<'de> Deserialize<'de> for ToolEffect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Ok(value) = serde_json::Value::deserialize(deserializer) else {
            return Ok(Self::cautious());
        };
        let Some(fields) = value.as_object() else {
            return Ok(Self::cautious());
        };
        let ask = match fields.get("ask").and_then(serde_json::Value::as_str) {
            Some("never") => ToolAsk::Never,
            Some("default") => ToolAsk::Default,
            Some("each-time") => ToolAsk::EachTime,
            _ => return Ok(Self::cautious()),
        };
        let (Some(changes), Some(reversible), Some(leaves)) = (
            fields.get("changes").and_then(serde_json::Value::as_bool),
            fields
                .get("reversible")
                .and_then(serde_json::Value::as_bool),
            fields.get("leaves").and_then(serde_json::Value::as_bool),
        ) else {
            return Ok(Self::cautious());
        };
        if fields.len() != 4 {
            return Ok(Self::cautious());
        }
        Ok(Self {
            changes,
            reversible,
            leaves,
            ask,
        })
    }
}

/// What a tool does for the user's mails, as its manifest declares it: the
/// core's guards on mails go by it, never by the tool's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MailUse {
    /// It reads mails.
    Reads,
    /// It writes a mail that is not sent.
    Drafts,
    /// It sends a mail, to the people its `to` and `cc` arguments name.
    Sends,
}

/// How the permission gate resolves a missing folder segment in a tool's
/// path argument before canonicalization (ADR-0092).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PathLookup {
    /// Only exact names: used for Jarvis's own folders, guarded folder lists,
    /// and tools that change files so an approximate match never redirects a
    /// write, move, rename or deletion.
    Exact,
    /// Also matches a missing folder segment against the single directory in
    /// its parent heard the same (case, accents and separators ignored): used
    /// for tools that only read or open, never for files or ambiguous names.
    SpokenFolders,
}
