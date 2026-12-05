//! [`ConfigPermissions`]: records the permission settings in
//! `permissions.toml`, behind the protocol's [`PermissionStore`] port, for
//! the core's `PermissionGate` (JAR-8). The settings are read at start with
//! [`load_permissions`](crate::load_permissions).

use std::path::PathBuf;

use jarvis_protocol::{PermissionSettings, PermissionStore, StoreError};
use parking_lot::Mutex;

use crate::config::save_permissions;

/// The `permissions.toml` of the data folder.
///
/// The records are made one at a time: Windows refuses two renames over the
/// same file at once (`AGENTS.md`).
#[derive(Debug)]
pub struct ConfigPermissions {
    path: PathBuf,
    write: Mutex<()>,
}

impl ConfigPermissions {
    /// Records in the `permissions.toml` at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            write: Mutex::new(()),
        }
    }
}

impl PermissionStore for ConfigPermissions {
    fn save(&self, settings: &PermissionSettings) -> Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        save_permissions(&self.path, settings).map_err(|err| StoreError::Write(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{Decision, PermissionRule, ValidationMode};

    use super::*;
    use crate::config::load_permissions;

    fn settings(revision: u32) -> PermissionSettings {
        PermissionSettings {
            revision,
            validation: ValidationMode::Sensitive,
            rules: vec![PermissionRule {
                tool: "files.delete".to_owned(),
                argument: Some("/path".to_owned()),
                pattern: Some("C:\\Users\\me\\Drafts\\*".to_owned()),
                effect: Decision::Allow,
            }],
            protected_folders: vec!["C:\\Windows".to_owned()],
        }
    }

    #[test]
    fn saves_the_settings() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        let store = ConfigPermissions::new(&path);
        store.save(&settings(3)).unwrap();
        assert_eq!(load_permissions(&path).unwrap(), Some(settings(3)));
    }

    #[test]
    fn saves_made_at_once_all_succeed() {
        // Without the lock, Windows refuses some of the renames.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        let store = ConfigPermissions::new(&path);
        std::thread::scope(|scope| {
            for revision in 0..16 {
                let store = &store;
                scope.spawn(move || store.save(&settings(revision)).unwrap());
            }
        });
        assert!(load_permissions(&path).unwrap().is_some());
    }

    #[test]
    fn an_unwritable_file_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        // A folder where the file should be.
        let path = temp.path().join("permissions.toml");
        std::fs::create_dir(&path).unwrap();
        let err = ConfigPermissions::new(&path)
            .save(&settings(0))
            .unwrap_err();
        assert!(matches!(err, StoreError::Write(_)), "{err}");
    }
}
