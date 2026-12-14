//! The data folder and the files inside it (spec §6.6).

use std::fs;
use std::path::{Path, PathBuf};

use jarvis_protocol::PluginId;

use crate::error::{Result, StorageError};
use crate::plugins::MANIFEST_FILE;

/// Environment variable that moves the data folder (spec §6.6: the data
/// folder is configurable). Read at startup, since the configuration itself
/// lives in that folder.
pub const DATA_DIR_ENV: &str = "JARVIS_DATA_DIR";

/// Name of the folder created under the local application data folder.
const APP_FOLDER: &str = "Jarvis";

/// Jarvis's data folder, `Jarvis` in the system's local data folder by
/// default (ADR-0012, ADR-0014).
///
/// It holds all local data. It is a protected folder: tools cannot write
/// into it (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDir {
    root: PathBuf,
}

impl DataDir {
    /// Uses `root` as the data folder.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The data folder for this run: [`DATA_DIR_ENV`] when set and not
    /// empty, else `Jarvis` under the local application data folder
    /// (`%LOCALAPPDATA%` on Windows).
    ///
    /// # Errors
    ///
    /// [`StorageError::NoDataDir`] when the variable is unset and the system
    /// reports no local application data folder.
    pub fn resolve() -> Result<Self> {
        match std::env::var_os(DATA_DIR_ENV) {
            Some(dir) if !dir.is_empty() => Ok(Self::new(dir)),
            _ => dirs::data_local_dir()
                .map(|base| Self::new(base.join(APP_FOLDER)))
                .ok_or(StorageError::NoDataDir),
        }
    }

    /// Creates the data folder and its subfolders if they are missing, then
    /// gathers into `plugin-data/` the plugins' data kept under `plugins/`
    /// (see [`Self::gather_plugin_data`]).
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] when a folder cannot be created.
    pub fn create(&self) -> Result<()> {
        for dir in [
            self.root.clone(),
            self.plugin_data_dir(),
            self.models_dir(),
            self.logs_dir(),
        ] {
            fs::create_dir_all(&dir).map_err(|source| StorageError::Io { path: dir, source })?;
        }
        self.gather_plugin_data();
        Ok(())
    }

    /// Moves each plugin's data folder found in `plugins/` of the data folder
    /// to `plugin-data/`, whole, by a rename: a folder named after a plugin
    /// id (`jarvis.<name>`) that holds no manifest is a plugin's data, never
    /// a plugin. `plugins/` is where an installation in this same folder
    /// keeps the build's plugins, which Jarvis reads at start; their folders
    /// hold a manifest and stay.
    ///
    /// Nothing is lost: a folder whose place in `plugin-data/` is taken
    /// stays where it is, and a folder that cannot be moved too; both are
    /// logged and Jarvis starts. Blocking file I/O, run at start while no
    /// plugin runs.
    pub fn gather_plugin_data(&self) {
        let source = self.root.join("plugins");
        let entries = match fs::read_dir(&source) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => {
                tracing::warn!(folder = %source.display(), %error, "plugins' data: cannot list the folder");
                return;
            }
        };
        for entry in entries.flatten() {
            let from = entry.path();
            let name = entry.file_name();
            let is_data = name
                .to_str()
                .is_some_and(|name| name.starts_with("jarvis."))
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
                && matches!(
                    fs::symlink_metadata(from.join(MANIFEST_FILE)),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound
                );
            if !is_data {
                continue;
            }
            let to = self.plugin_data_dir().join(&name);
            if fs::symlink_metadata(&to).is_ok() {
                tracing::warn!(
                    from = %from.display(),
                    to = %to.display(),
                    "plugins' data: left in place, its folder in plugin-data exists"
                );
                continue;
            }
            match fs::rename(&from, &to) {
                Ok(()) => {
                    tracing::info!(from = %from.display(), to = %to.display(), "plugins' data: moved");
                }
                Err(error) => tracing::warn!(
                    from = %from.display(),
                    to = %to.display(),
                    %error,
                    "plugins' data: cannot move the folder"
                ),
            }
        }
    }

    /// The data folder itself.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `config.toml`: core settings and model profiles.
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    /// `permissions.toml`: rules, each tool's permission among them, and the
    /// protected and forbidden folders.
    #[must_use]
    pub fn permissions_file(&self) -> PathBuf {
        self.root.join("permissions.toml")
    }

    /// `jarvis.db`: sessions, turns and memory.
    #[must_use]
    pub fn database_file(&self) -> PathBuf {
        self.root.join("jarvis.db")
    }

    /// `plugin-data/`: one folder per plugin, holding its own data. Never
    /// `plugins/`: an installation in this same folder keeps the build's
    /// plugins there, and every folder of it is read as a plugin.
    #[must_use]
    pub fn plugin_data_dir(&self) -> PathBuf {
        self.root.join("plugin-data")
    }

    /// `plugin-data/<id>/`: a plugin's own data. The id is validated by the
    /// manifest (`jarvis.[a-z0-9_-]+`), so it is a safe folder name.
    #[must_use]
    pub fn plugin_data(&self, plugin: &PluginId) -> PathBuf {
        self.plugin_data_dir().join(plugin.as_str())
    }

    /// `models/`: GGUF and ONNX files.
    #[must_use]
    pub fn models_dir(&self) -> PathBuf {
        self.root.join("models")
    }

    /// `logs/`: JSON Lines logs.
    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_live_under_the_root() {
        let dir = DataDir::new("C:/data/Jarvis");
        assert_eq!(dir.config_file(), Path::new("C:/data/Jarvis/config.toml"));
        assert_eq!(dir.database_file(), Path::new("C:/data/Jarvis/jarvis.db"));
        assert_eq!(
            dir.plugin_data(&PluginId::new("jarvis.files")),
            Path::new("C:/data/Jarvis/plugin-data/jarvis.files")
        );
    }

    #[test]
    fn create_makes_every_folder() {
        let temp = tempfile::tempdir().unwrap();
        let dir = DataDir::new(temp.path().join("Jarvis"));
        dir.create().unwrap();
        for folder in [
            dir.root().to_path_buf(),
            dir.plugin_data_dir(),
            dir.models_dir(),
            dir.logs_dir(),
        ] {
            assert!(folder.is_dir(), "{} missing", folder.display());
        }
        dir.create().unwrap(); // idempotent
    }
}
