//! The data folder and the files inside it (spec §6.6).

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use jarvis_protocol::PluginId;

use crate::error::{Result, StorageError};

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
        Self::resolve_from(std::env::var_os(DATA_DIR_ENV), dirs::data_local_dir())
    }

    /// [`DataDir::resolve`] with the variable's value and the system folder
    /// given, so that a test changes neither.
    fn resolve_from(variable: Option<OsString>, local_data: Option<PathBuf>) -> Result<Self> {
        match variable {
            Some(dir) if !dir.is_empty() => Ok(Self::new(dir)),
            _ => local_data
                .map(|base| Self::new(base.join(APP_FOLDER)))
                .ok_or(StorageError::NoDataDir),
        }
    }

    /// Creates the data folder and its subfolders if they are missing.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] when a folder cannot be created.
    pub fn create(&self) -> Result<()> {
        for dir in [
            self.root.clone(),
            self.plugins_dir(),
            self.models_dir(),
            self.logs_dir(),
        ] {
            fs::create_dir_all(&dir).map_err(|source| StorageError::Io { path: dir, source })?;
        }
        Ok(())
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

    /// `permissions.toml`: validation level, rules and protected folders.
    #[must_use]
    pub fn permissions_file(&self) -> PathBuf {
        self.root.join("permissions.toml")
    }

    /// `jarvis.db`: sessions, turns and memory.
    #[must_use]
    pub fn database_file(&self) -> PathBuf {
        self.root.join("jarvis.db")
    }

    /// `plugins/`: one folder per plugin.
    #[must_use]
    pub fn plugins_dir(&self) -> PathBuf {
        self.root.join("plugins")
    }

    /// `plugins/<id>/`: a plugin's own data. The id is validated by the
    /// manifest (`jarvis.[a-z0-9_-]+`), so it is a safe folder name.
    #[must_use]
    pub fn plugin_dir(&self, plugin: &PluginId) -> PathBuf {
        self.plugins_dir().join(plugin.as_str())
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
        assert_eq!(
            dir.permissions_file(),
            Path::new("C:/data/Jarvis/permissions.toml")
        );
        assert_eq!(dir.database_file(), Path::new("C:/data/Jarvis/jarvis.db"));
        assert_eq!(
            dir.plugin_dir(&PluginId::new("jarvis.files")),
            Path::new("C:/data/Jarvis/plugins/jarvis.files")
        );
    }

    #[test]
    fn resolve_prefers_a_non_empty_variable() {
        let local = Some(PathBuf::from("C:/local"));
        let from_variable =
            DataDir::resolve_from(Some(OsString::from("D:/data")), local.clone()).unwrap();
        assert_eq!(from_variable.root(), Path::new("D:/data"));

        // An empty variable is ignored, like an unset one.
        for variable in [None, Some(OsString::new())] {
            let dir = DataDir::resolve_from(variable, local.clone()).unwrap();
            assert_eq!(dir.root(), Path::new("C:/local/Jarvis"));
        }

        assert!(matches!(
            DataDir::resolve_from(None, None),
            Err(StorageError::NoDataDir)
        ));
    }

    #[test]
    fn create_makes_every_folder() {
        let temp = tempfile::tempdir().unwrap();
        let dir = DataDir::new(temp.path().join("Jarvis"));
        dir.create().unwrap();
        for folder in [
            dir.root().to_path_buf(),
            dir.plugins_dir(),
            dir.models_dir(),
            dir.logs_dir(),
        ] {
            assert!(folder.is_dir(), "{} missing", folder.display());
        }
        dir.create().unwrap(); // idempotent
    }
}
