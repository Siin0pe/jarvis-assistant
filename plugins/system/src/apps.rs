//! An application the system lists, and how many are read.

use std::path::PathBuf;

/// Shortcuts read at most, proposed: far above a Start menu's few hundred,
/// a bound on the time a folder full of links could take.
pub const APPS_MAX: usize = 2_000;

/// An application the system lists: its name and the shortcut that opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The name the user knows it by: the shortcut's name.
    pub name: String,
    /// The shortcut the system opens it with.
    pub shortcut: PathBuf,
}
