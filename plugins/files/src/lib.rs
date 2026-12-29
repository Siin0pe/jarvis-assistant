//! `jarvis.files` (ADR-0063): the files plugin's MCP server.
//!
//! The permission gate checks and canonicalizes every path before a call
//! reaches this server (ADR-0007, ADR-0028). The server still refuses what a
//! canonical path never is: a relative path, a `..`, a symbolic link.
//!
//! ```
//! assert_eq!(jarvis_files::TEXT_MAX_BYTES, 256 * 1024);
//! ```

#![forbid(unsafe_code)]
mod bin;
mod change;
mod drives;
mod error;
mod journal;
mod look;
mod path;
mod picture;
mod server;

pub use change::{Rename, delete, move_to, rename, write};
pub use error::FilesError;
pub use journal::{Action, Change, JOURNAL_MAX};
pub use look::{Content, SEARCH_MAX_RESULTS, SEARCH_MAX_VISITED, list, read, search};
pub use path::{LIST_MAX, READ_MAX_BYTES, TEXT_MAX_BYTES};
pub use picture::Picture;
pub use server::FilesServer;
