//! Linux: a folder in the desktop's file manager.

use std::io;
use std::path::Path;

use super::environment::image;
use super::launcher::launch;
use crate::contract::FolderOpener;

/// The system's file manager.
pub(crate) struct SystemFolders;

impl FolderOpener for SystemFolders {
    fn open(&self, folder: &Path) -> io::Result<()> {
        // `open` tries more launchers, but gives them the image's environment.
        if image().is_some() {
            launch("open", folder.as_os_str())
        } else {
            open::that_detached(folder)
        }
    }
}
