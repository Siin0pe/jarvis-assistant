//! `folder.open`: opens Jarvis's data folder, its logs or its models folder
//! in the system's file manager. The HUD names the folder, never a path, so
//! a page in the webview cannot have anything else opened.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{Command, CommandError, CommandOutcome, JarvisFolder};

use crate::routing::Handler;

/// Opens a folder with the system's file manager; blocking.
pub(crate) type OpenFolder = dyn Fn(&str) -> anyhow::Result<()> + Send + Sync;

/// Jarvis's folders, and how to open one.
pub(crate) struct FolderService {
    data: PathBuf,
    logs: PathBuf,
    models: PathBuf,
    open: Box<OpenFolder>,
}

impl FolderService {
    /// The service over the data folder `data`, its logs `logs` and its
    /// models folder `models`.
    pub(crate) fn new(
        data: PathBuf,
        logs: PathBuf,
        models: PathBuf,
        open: Box<OpenFolder>,
    ) -> Arc<Self> {
        Arc::new(Self {
            data,
            logs,
            models,
            open,
        })
    }

    fn path(&self, folder: JarvisFolder) -> &Path {
        match folder {
            JarvisFolder::Data => &self.data,
            JarvisFolder::Logs => &self.logs,
            JarvisFolder::Models => &self.models,
        }
    }

    /// Opens `folder` on a blocking thread: the file manager is started by
    /// the system. The path is never logged, it holds the user's name.
    async fn run(self: Arc<Self>, folder: JarvisFolder, command: &'static str) -> CommandOutcome {
        let opened = tauri::async_runtime::spawn_blocking(move || {
            let path = self
                .path(folder)
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("the folder's path is not valid Unicode"))?;
            (self.open)(path)
        })
        .await;
        match opened {
            Ok(Ok(())) => CommandOutcome::Accepted,
            Ok(Err(_)) => {
                tracing::warn!(?folder, "the system could not open the folder");
                unavailable(command)
            }
            Err(err) => {
                tracing::error!(?folder, error = %err, "the folder's task failed");
                unavailable(command)
            }
        }
    }
}

fn unavailable(command: &str) -> CommandOutcome {
    CommandOutcome::Rejected {
        error: CommandError::Unavailable {
            command: command.to_owned(),
        },
    }
}

#[async_trait]
impl Handler for Arc<FolderService> {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let name = command.name();
        match command {
            Command::FolderOpen { folder } => Ok(Arc::clone(self).run(folder, name).await),
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests;
