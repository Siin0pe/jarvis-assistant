//! What the permission gate needs from outside the core: the canonical form
//! of a path, whether a folder is empty, and the server that knows an online
//! object before its card is shown (ADR-0023, ADR-0130, ADR-0145). The
//! core reads no file and reaches no server on its own.

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use jarvis_protocol::{McpSession, ToolCall};

pub use jarvis_protocol::PathLookup;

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

/// Gives the gate the server that answers for a call, which refuses it, names
/// the object it acts on and words its card (ADR-0145).
pub trait ObjectReader: Send + Sync + Debug {
    /// The session running `call`'s tool, `None` when none does. The gate
    /// takes it once for a step: a connection detached meanwhile does not
    /// change who refuses, names and words it.
    fn session(&self, call: &ToolCall) -> Option<Arc<dyn McpSession>>;
}
