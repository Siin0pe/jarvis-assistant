//! What a tool does to the user's data, as its manifest says it: a leaf the
//! manifest and the parsed rules both import (ADR-0116).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a tool does to the user's data, as its manifest declares it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ToolAccess {
    /// It only reads: no announcement. A folder that holds a guarded one is
    /// judged as a change would be, since the tool may walk the tree below
    /// its paths and return what is inside the data folder, a folder the
    /// user forbids or a protected folder (ADR-0054).
    Reads,
    /// It only reads the path it is given and what is directly in it, never
    /// what is below: a listing of one folder. Only then is a parent of a
    /// guarded folder not judged (ADR-0054).
    ReadsShallow,
    /// It changes no data, but the gate announces it like a change: a
    /// search that walks folders (ADR-0063). Only the HUD reads the
    /// difference, to say what the tool does to the data; the gate judges it
    /// as `Changes` (ADR-0107).
    ChangesNothing,
    /// It changes something: announced, and asked when `confirm` says so.
    #[default]
    Changes,
}

impl ToolAccess {
    /// Whether the tool only reads (`Reads`, `ReadsShallow`): neither
    /// announced nor asked.
    #[must_use]
    pub const fn reads_only(self) -> bool {
        matches!(self, Self::Reads | Self::ReadsShallow)
    }

    /// Whether the tool reads one level only (`ReadsShallow`).
    #[must_use]
    pub const fn shallow(self) -> bool {
        matches!(self, Self::ReadsShallow)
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
    /// Only exact names and case differences: used for Jarvis's own folders,
    /// guarded folder lists, and tools that change files so an approximate
    /// match never redirects a write, move, rename or deletion.
    Exact,
    /// Also matches a missing folder segment against the single directory in
    /// its parent heard the same (case, accents and separators ignored): used
    /// for tools that only read or open, never for files or ambiguous names.
    SpokenFolders,
}
