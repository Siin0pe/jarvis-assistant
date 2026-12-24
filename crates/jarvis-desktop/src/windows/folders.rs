//! Windows: a folder in the system's file manager.

use crate::contract::FolderOpener;

/// The system's file manager.
pub(crate) struct SystemFolders;

impl FolderOpener for SystemFolders {}
