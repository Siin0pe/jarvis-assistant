//! What the permission gate needs from outside the core: the canonical form
//! of a path, and whether a folder is empty. The core reads no file (ADR-0023); the application resolves
//! paths on the real file system.

use std::fmt::Debug;
use std::io;

/// Resolves paths for the protected folder check (ADR-0007, input handling
/// §3): links followed, `..` and alternate spellings removed, so a path
/// cannot reach a protected folder another way.
pub trait PathResolver: Send + Sync + Debug {
    /// The canonical, absolute form of `path`. A path that does not exist yet
    /// (a file to create) resolves through its nearest existing folder.
    ///
    /// # Errors
    ///
    /// When the path cannot be resolved, for example a relative path or a
    /// drive that does not exist: the call is then refused.
    fn canonicalize(&self, path: &str) -> io::Result<String>;

    /// Whether `canonical`, as [`canonicalize`](Self::canonicalize) gave it,
    /// is a folder that holds something. `false` for an empty folder, a file,
    /// or a path that does not exist.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read: the call is then refused, as the user
    /// could not be told what goes with it (ADR-0130).
    fn holds_entries(&self, canonical: &str) -> io::Result<bool>;
}
