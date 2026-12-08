//! The data folder (JAR-212): every path under its root, the folders it
//! creates, and the variable that moves it.

use std::fs;
use std::path::Path;
use std::process::Command;

use jarvis_protocol::PluginId;
use jarvis_storage::{DATA_DIR_ENV, DataDir, StorageError};

#[test]
fn every_file_and_folder_lives_under_the_root() {
    let dir = DataDir::new("C:/data/Jarvis");
    assert_eq!(dir.config_file(), Path::new("C:/data/Jarvis/config.toml"));
    assert_eq!(
        dir.permissions_file(),
        Path::new("C:/data/Jarvis/permissions.toml")
    );
    assert_eq!(dir.database_file(), Path::new("C:/data/Jarvis/jarvis.db"));
    assert_eq!(dir.plugins_dir(), Path::new("C:/data/Jarvis/plugins"));
    assert_eq!(
        dir.plugin_dir(&PluginId::new("jarvis.files")),
        Path::new("C:/data/Jarvis/plugins/jarvis.files")
    );
    assert_eq!(dir.models_dir(), Path::new("C:/data/Jarvis/models"));
    assert_eq!(dir.wakeword_dir(), Path::new("C:/data/Jarvis/wakeword"));
    assert_eq!(dir.logs_dir(), Path::new("C:/data/Jarvis/logs"));
}

#[test]
fn create_names_the_folder_it_could_not_create() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Jarvis");
    fs::create_dir(&root).unwrap();
    // A file where the plugins folder goes: the root is made, then the
    // subfolder fails, and the error names it.
    fs::write(root.join("plugins"), "").unwrap();
    let dir = DataDir::new(&root);

    let Err(StorageError::Io { path, .. }) = dir.create() else {
        panic!("expected an I/O error");
    };
    assert_eq!(path, dir.plugins_dir());
}

/// The child process's marker of the test below.
const RESOLVE_CHILD: &str = "JARVIS_TEST_RESOLVE_CHILD";

#[test]
fn resolve_uses_the_variable_when_it_is_set() {
    if std::env::var_os(RESOLVE_CHILD).is_some() {
        let wanted = std::env::var_os(DATA_DIR_ENV).unwrap();
        assert_eq!(DataDir::resolve().unwrap().root(), Path::new(&wanted));
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let wanted = temp.path().join("my data");
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "resolve_uses_the_variable_when_it_is_set"])
        .env(RESOLVE_CHILD, "1")
        .env(DATA_DIR_ENV, &wanted)
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}

/// The child process's marker of the test below.
const EMPTY_CHILD: &str = "JARVIS_TEST_EMPTY_DATA_DIR_CHILD";

#[test]
fn an_empty_variable_falls_back_to_the_system_folder() {
    if std::env::var_os(EMPTY_CHILD).is_some() {
        let dir = DataDir::resolve().unwrap();
        assert!(
            dir.root().ends_with("Jarvis"),
            "an empty {} gave {:?}",
            DATA_DIR_ENV,
            dir.root()
        );
        assert_ne!(dir.root(), Path::new(""));
        return;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "an_empty_variable_falls_back_to_the_system_folder",
        ])
        .env(EMPTY_CHILD, "1")
        .env(DATA_DIR_ENV, "")
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}

/// The child process's marker of the test below.
const NO_VAR_CHILD: &str = "JARVIS_TEST_NO_DATA_DIR_CHILD";

#[test]
fn without_the_variable_the_folder_is_under_the_local_data_folder() {
    if std::env::var_os(NO_VAR_CHILD).is_some() {
        let dir = DataDir::resolve().unwrap();
        assert!(dir.root().ends_with("Jarvis"), "{:?}", dir.root());
        return;
    }
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "without_the_variable_the_folder_is_under_the_local_data_folder",
        ])
        .env(NO_VAR_CHILD, "1")
        .env_remove(DATA_DIR_ENV)
        .status()
        .unwrap();
    assert!(status.success(), "the child test failed: {status}");
}
