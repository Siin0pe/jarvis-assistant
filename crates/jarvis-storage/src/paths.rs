//! The data folder and the files inside it (spec §6.6).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jarvis_protocol::PluginId;

use crate::config::{Config, ModelsFolder};
use crate::error::{Result, StorageError};
use crate::plugins::MANIFEST_FILE;

/// Environment variable that moves the data folder (spec §6.6: the data
/// folder is configurable). Read at startup, since the configuration itself
/// lives in that folder.
pub const DATA_DIR_ENV: &str = "JARVIS_DATA_DIR";

/// Name of the folder created under the local application data folder.
const APP_FOLDER: &str = "Jarvis";

/// File in the data folder that names the chosen models folder to the
/// Windows uninstaller (ADR-0128): UTF-16LE, with a BOM and a line end.
pub const MODELS_FOLDER_FILE: &str = "models-folder.txt";

/// Jarvis's data folder, `Jarvis` in the system's local data folder by
/// default (ADR-0012, ADR-0014).
///
/// It holds all local data. It is a protected folder: tools cannot write
/// into it (ADR-0007). The models folder it names with `modelsFolder` is
/// guarded the same way (ADR-0128).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDir {
    root: PathBuf,
    /// The models folder `config.toml` names (`modelsFolder`, ADR-0128);
    /// `None` keeps `<root>/models/`.
    models_folder: Option<ModelsFolder>,
}

impl DataDir {
    /// Uses `root` as the data folder, with models in `<root>/models/`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            models_folder: None,
        }
    }

    /// The data folder for this run: [`DATA_DIR_ENV`] when set and not
    /// empty, else `Jarvis` under the local application data folder
    /// (`%LOCALAPPDATA%` on Windows), with the models folder its
    /// `config.toml` names.
    ///
    /// # Errors
    ///
    /// [`StorageError::NoDataDir`] when the variable is unset and the system
    /// reports no local application data folder, and [`StorageError::Io`] or
    /// [`StorageError::TomlRead`] when `config.toml` cannot be read.
    pub fn resolve() -> Result<Self> {
        let root = match std::env::var_os(DATA_DIR_ENV) {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => dirs::data_local_dir()
                .ok_or(StorageError::NoDataDir)?
                .join(APP_FOLDER),
        };
        Self::open(root)
    }

    /// The data folder at `root`, with the models folder its `config.toml`
    /// names (`modelsFolder`, ADR-0128); a missing file keeps
    /// `<root>/models/`.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] when `config.toml` cannot be read, and
    /// [`StorageError::TomlRead`] when it does not match [`Config`].
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let config = Config::load(&root.join("config.toml"))?;
        Ok(Self {
            root,
            models_folder: config.models_folder,
        })
    }

    /// Uses `models_folder` as the models folder, or `<root>/models/` when
    /// `None`.
    #[must_use]
    pub fn with_models_folder(mut self, models_folder: Option<ModelsFolder>) -> Self {
        self.models_folder = models_folder;
        self
    }

    /// Creates the data folder and its subfolders if they are missing, then
    /// rewrites `models-folder.txt` for the Windows uninstaller and gathers
    /// into `plugin-data/` the plugins' data kept under `plugins/` (see
    /// [`Self::gather_plugin_data`]).
    ///
    /// A chosen models folder is never created here: its disk may be absent,
    /// and Jarvis starts without writing there (ADR-0128).
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] when a folder or the pointer file cannot be
    /// created or written.
    pub fn create(&self) -> Result<()> {
        for dir in [self.root.clone(), self.plugin_data_dir()] {
            fs::create_dir_all(&dir).map_err(|source| StorageError::Io { path: dir, source })?;
        }
        match &self.models_folder {
            Some(folder) => {
                if !folder.path().is_dir() {
                    tracing::warn!(
                        folder = %folder.path().display(),
                        "the models folder is missing: Jarvis starts without creating it"
                    );
                }
            }
            None => {
                let models = self.default_models_dir();
                fs::create_dir_all(&models).map_err(|source| StorageError::Io {
                    path: models,
                    source,
                })?;
            }
        }
        let logs = self.logs_dir();
        fs::create_dir_all(&logs).map_err(|source| StorageError::Io { path: logs, source })?;
        self.write_models_pointer()?;
        self.gather_plugin_data();
        Ok(())
    }

    /// Rewrites [`MODELS_FOLDER_FILE`] from the `modelsFolder` key, or
    /// removes it when the key is absent (ADR-0128).
    fn write_models_pointer(&self) -> Result<()> {
        let path = self.root.join(MODELS_FOLDER_FILE);
        match &self.models_folder {
            Some(folder) => {
                let mut bytes = vec![0xFF, 0xFE];
                for unit in folder.text().encode_utf16() {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
                for unit in "\r\n".encode_utf16() {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
                crate::atomic::write_atomic(&path, &bytes)
                    .map_err(|source| StorageError::Io { path, source })
            }
            None => match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(source) => Err(StorageError::Io { path, source }),
            },
        }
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

    /// `models/` of the data folder, or the chosen folder (`modelsFolder`,
    /// ADR-0128): GGUF and ONNX files.
    #[must_use]
    pub fn models_dir(&self) -> PathBuf {
        match &self.models_folder {
            Some(folder) => folder.path().to_path_buf(),
            None => self.default_models_dir(),
        }
    }

    /// `<data>/models/`, used when `config.toml` names no models folder.
    fn default_models_dir(&self) -> PathBuf {
        self.root.join("models")
    }

    /// The models folder `config.toml` names, `None` for `<data>/models/`.
    #[must_use]
    pub fn models_folder(&self) -> Option<&ModelsFolder> {
        self.models_folder.as_ref()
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
