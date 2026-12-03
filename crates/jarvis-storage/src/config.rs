//! TOML files: `config.toml` and `permissions.toml` (spec §6.6).
//!
//! Each file is parsed into its protocol type, so an unknown or mistyped key
//! is refused. Writes go through a temporary file and a rename, so a crash
//! never leaves a half-written file.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use jarvis_protocol::{CoreSettings, ModelProfile, ModelProfileId, PermissionSettings};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{Result, StorageError};

/// Content of `config.toml`. Every key is `camelCase`, as in the protocol
/// types the file is parsed into ([`CoreSettings`], [`ModelProfile`]).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// The profile in use (`profile.select`); `None` uses the first one.
    #[serde(default)]
    pub active_profile: Option<ModelProfileId>,
    /// Settings of Jarvis itself.
    #[serde(default)]
    pub settings: CoreSettings,
    /// Model profiles (EF-12).
    #[serde(default)]
    pub profiles: Vec<ModelProfile>,
}

impl Config {
    /// Reads `path`; a missing file gives the default configuration.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] when the file cannot be read, and
    /// [`StorageError::TomlRead`] when it does not match [`Config`].
    pub fn load(path: &Path) -> Result<Self> {
        Ok(read_toml(path)?.unwrap_or_default())
    }

    /// Writes the configuration to `path`, replacing it atomically.
    ///
    /// # Errors
    ///
    /// [`StorageError::TomlWrite`] or [`StorageError::Io`].
    pub fn save(&self, path: &Path) -> Result<()> {
        write_toml(path, self)
    }
}

/// Reads `permissions.toml`; `None` when the file does not exist yet, so the
/// permission gate applies its defaults (JAR-8).
///
/// # Errors
///
/// [`StorageError::Io`] when the file cannot be read, and
/// [`StorageError::TomlRead`] when it does not match [`PermissionSettings`].
pub fn load_permissions(path: &Path) -> Result<Option<PermissionSettings>> {
    read_toml(path)
}

/// Writes `permissions.toml`, replacing it atomically.
///
/// # Errors
///
/// [`StorageError::TomlWrite`] or [`StorageError::Io`].
pub fn save_permissions(path: &Path, settings: &PermissionSettings) -> Result<()> {
    write_toml(path, settings)
}

fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(io_error(path, source)),
    };
    toml::from_str(&text)
        .map(Some)
        .map_err(|source| StorageError::TomlRead {
            path: path.to_path_buf(),
            source,
        })
}

fn write_toml<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = toml::to_string_pretty(value).map_err(|source| StorageError::TomlWrite {
        path: path.to_path_buf(),
        source,
    })?;
    let temp = temp_path(path);
    write_synced(&temp, text.as_bytes()).map_err(|source| io_error(&temp, source))?;
    // `rename` replaces an existing file, on Windows too.
    fs::rename(&temp, path).map_err(|source| io_error(path, source))
}

/// Writes `bytes` and flushes them to the disk before returning, so the
/// rename that follows never exposes an empty or truncated file after a
/// power loss.
///
/// No test covers this: a power loss cannot be simulated in a unit test,
/// and the tools that test crash safety only run on Linux. The
/// rename itself is not written through, so a power loss right after a
/// save can bring back the previous file, complete.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

fn io_error(path: &Path, source: io::Error) -> StorageError {
    StorageError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{ProfileKind, ValidationMode};

    fn profile() -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new("local"),
            kind: ProfileKind::Standard,
            base_url: "http://127.0.0.1:8080".into(),
            model: "model.gguf".into(),
            mmproj: None,
            ctx_size: 32_768,
            local: true,
        }
    }

    #[test]
    fn missing_config_gives_defaults() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config::load(&temp.path().join("config.toml")).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn config_round_trips() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let config = Config {
            active_profile: Some(ModelProfileId::new("local")),
            settings: CoreSettings::default(),
            profiles: vec![profile()],
        };
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), config);

        // One key style in the whole file: camelCase.
        let text = fs::read_to_string(&path).unwrap();
        for key in ["activeProfile", "idleTimeoutMs", "baseUrl", "ctxSize"] {
            assert!(
                text.contains(key),
                "{key} missing in:
{text}"
            );
        }
        for key in ["active_profile", "base_url", "ctx_size"] {
            assert!(
                !text.contains(key),
                "{key} found in:
{text}"
            );
        }
        assert!(!temp_path(&path).exists(), "temporary file left behind");
    }

    #[test]
    fn unknown_key_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "unknown_key = 1\n").unwrap();
        assert!(matches!(
            Config::load(&path),
            Err(StorageError::TomlRead { .. })
        ));
    }

    #[test]
    fn permissions_round_trip() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        assert_eq!(load_permissions(&path).unwrap(), None);
        let settings = PermissionSettings {
            revision: 3,
            validation: ValidationMode::default(),
            rules: Vec::new(),
            protected_folders: vec![r"C:\Windows".into()],
        };
        save_permissions(&path, &settings).unwrap();
        assert_eq!(load_permissions(&path).unwrap(), Some(settings));
    }
}
