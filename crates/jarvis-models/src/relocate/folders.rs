//! The folders and files of a models folder move, one type per role
//! (ADR-0243): [`CurrentFolder`], [`DefaultFolder`] and [`Destination`]
//! prevent swapping them when checking, copying or cleaning, and the
//! internal file types keep copy rollback on destination files and cleanup
//! on previous files. A leaf: it imports nothing of the parent module.

use std::path::{Path, PathBuf};

use jarvis_protocol::PreviousModelsFolder;

/// The models folder currently in use on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentFolder(PathBuf);

impl CurrentFolder {
    /// Wraps the path of the models folder currently in use.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// The path on disk.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A file inside the current models folder at `relative`.
    pub(super) fn file(&self, relative: &Path) -> SourceFile {
        SourceFile(self.0.join(relative))
    }
}

/// The default `<data>/models/` folder on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultFolder(PathBuf);

impl DefaultFolder {
    /// Wraps the path of the default models folder.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// The path on disk.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// This default folder as a move's destination.
    pub(super) fn as_destination(&self) -> Destination {
        Destination(self.0.clone())
    }
}

/// The destination folder a models folder move checks or copies into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination(PathBuf);

impl Destination {
    /// Wraps the path of a move's destination folder.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    /// The path on disk.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A file inside the destination folder at `relative`.
    pub(super) fn file(&self, relative: &Path) -> DestinationFile {
        DestinationFile(self.0.join(relative))
    }
}

/// A file inside [`CurrentFolder`], read only during a move or cleanup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SourceFile(PathBuf);

impl SourceFile {
    /// The path on disk.
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

/// A file inside [`Destination`], the only kind a cancelled or failed copy
/// may delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DestinationFile(PathBuf);

impl DestinationFile {
    /// The path on disk.
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

/// A file inside [`PreviousModelsFolder`], the only kind the next start's
/// cleanup may delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PreviousFile(PathBuf);

impl PreviousFile {
    /// A file inside `folder` at `relative`.
    pub(super) fn in_folder(folder: &PreviousModelsFolder, relative: &Path) -> Self {
        Self(folder.path().join(relative))
    }

    /// The path on disk.
    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}
