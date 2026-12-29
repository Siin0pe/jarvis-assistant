//! What the permission gate needs from outside the core: the canonical form
//! of a path, whether a folder is empty, and the name of an online object read
//! from its server before a card is shown (ADR-0023, ADR-0130, ADR-0145). The
//! core reads no file and reaches no server on its own.

use std::fmt::Debug;
use std::io;

use async_trait::async_trait;
use jarvis_protocol::{CallObject, ToolCall, TurnId};
use tokio_util::sync::CancellationToken;

/// How [`PathResolver::canonicalize`] reads a missing folder name in a path
/// (ADR-0092).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// Resolves paths for the protected folder check (ADR-0007, input handling
/// §3): links followed, `..` and alternate spellings removed, so a path
/// cannot reach a protected folder another way.
pub trait PathResolver: Send + Sync + Debug {
    /// The canonical, absolute form of `path`, under `lookup`. A path that
    /// does not exist yet (a file to create) resolves through its nearest
    /// existing folder.
    ///
    /// # Errors
    ///
    /// When the path cannot be resolved, for example a relative path or a
    /// drive that does not exist: the call is then refused.
    fn canonicalize(&self, path: &str, lookup: PathLookup) -> io::Result<String>;

    /// Whether `path`, written as for [`canonicalize`](Self::canonicalize)
    /// under [`PathLookup::Exact`], is a folder that holds something. `false`
    /// for an empty folder, a file, or a path that does not exist.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read, or `path` is itself a link to a folder
    /// that holds something: the call is then refused, as the user could not
    /// be told what goes, or would lose another folder than the one they see
    /// (ADR-0130).
    fn holds_entries(&self, path: &str) -> io::Result<bool>;
}

/// Reads the name of the object a tool call acts on from its server before the
/// gate shows its card (for example a Google Drive file's title from
/// `get_file_metadata`, ADR-0145).
#[async_trait]
pub trait ObjectReader: Send + Sync + Debug {
    /// The lookup tool [`object`](Self::object) calls for `call`, when it
    /// needs one from the server. The gate checks whether the user set that
    /// tool to « Jamais » before calling [`object`](Self::object).
    fn lookup_tool(&self, call: &ToolCall) -> Option<&'static str>;

    /// The name of the object `call` acts on: [`CallObject::Unneeded`] when
    /// the tool needs none, [`CallObject::Named`] when the server named it, or
    /// [`CallObject::Unknown`] when it could not be read (the gate then
    /// refuses the step).
    async fn object(
        &self,
        turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> CallObject;
}
