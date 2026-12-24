//! What an install checks before it downloads: room on the disk.

use std::sync::Arc;

use tracing::warn;

use crate::error::{ModelsError, Result};
use crate::manifest::Model;
use crate::space::RESERVE;

use super::Installer;
use super::io::blocking;
use super::read::missing_bytes;

impl Installer {
    /// Refuses `model` when the disk has no room for what it still needs:
    /// before any byte is fetched, not after gigabytes. When the
    /// system cannot tell the free space, the install goes on.
    pub(super) async fn check_space(&self, model: &Model) -> Result<()> {
        // Copies: the blocking task takes its own, the install goes on with these.
        let (dest, model, free_space) = (
            self.dest.clone(),
            model.clone(),
            Arc::clone(&self.free_space),
        );
        let dir = self.model_dir(&model);
        let partial = self.partial_dir(&model);
        blocking(&self.dest, move || {
            let missing = missing_bytes(&model, &dir, &partial);
            if missing == 0 {
                return Ok(());
            }
            let needed = missing.saturating_add(RESERVE);
            match free_space(&dest) {
                Some(available) if available < needed => Err(ModelsError::NotEnoughSpace {
                    folder: dest,
                    needed,
                    available,
                }),
                Some(_) => Ok(()),
                None => {
                    warn!(folder = %dest.display(), "the free disk space is unknown, downloading anyway");
                    Ok(())
                }
            }
        })
        .await
    }
}
