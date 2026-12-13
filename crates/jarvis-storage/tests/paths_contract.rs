//! The data folder: every path under its root, the folders it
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
    assert_eq!(
        dir.plugin_data_dir(),
        Path::new("C:/data/Jarvis/plugin-data")
    );
    assert_eq!(
        dir.plugin_data(&PluginId::new("jarvis.files")),
        Path::new("C:/data/Jarvis/plugin-data/jarvis.files")
    );
    assert_eq!(dir.models_dir(), Path::new("C:/data/Jarvis/models"));
    assert_eq!(dir.logs_dir(), Path::new("C:/data/Jarvis/logs"));
}

#[test]
fn create_names_the_folder_it_could_not_create() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Jarvis");
    fs::create_dir(&root).unwrap();
    // A file where the plugins' data folder goes: the root is made, then
    // the subfolder fails, and the error names it.
    fs::write(root.join("plugin-data"), "").unwrap();
    let dir = DataDir::new(&root);

    let Err(StorageError::Io { path, .. }) = dir.create() else {
        panic!("expected an I/O error");
    };
    assert_eq!(path, dir.plugin_data_dir());
}

/// The data folder and the installation are one folder: `plugins/` holds
/// the build's plugins and the plugins' data. `create` moves the data to
/// `plugin-data/`, every file kept, and leaves the plugins.
#[test]
fn create_moves_the_plugins_data_out_of_the_plugins_folder() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Jarvis");
    let plugins = root.join("plugins");
    let shipped = plugins.join("reminders");
    fs::create_dir_all(&shipped).unwrap();
    fs::write(shipped.join("jarvis-plugin.toml"), "[plugin]").unwrap();
    let data = plugins.join("jarvis.reminders");
    fs::create_dir_all(data.join("nested")).unwrap();
    fs::write(data.join("reminders.json"), "{\"version\":1}").unwrap();
    fs::write(data.join("nested").join("kept"), "x").unwrap();
    let dir = DataDir::new(&root);

    dir.create().unwrap();

    let moved = dir.plugin_data(&PluginId::new("jarvis.reminders"));
    assert_eq!(
        fs::read_to_string(moved.join("reminders.json")).unwrap(),
        "{\"version\":1}"
    );
    assert_eq!(
        fs::read_to_string(moved.join("nested").join("kept")).unwrap(),
        "x"
    );
    assert!(!data.exists(), "the data is still in the plugins' folder");
    assert!(shipped.join("jarvis-plugin.toml").is_file());
    dir.create().unwrap(); // idempotent
    assert!(moved.join("reminders.json").is_file());
}

/// A plugin's data already in `plugin-data/` is never written over: the
/// folder found in `plugins/` stays where it is, untouched.
#[test]
fn create_never_writes_over_the_plugins_data_in_place() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("Jarvis");
    let dir = DataDir::new(&root);
    let id = PluginId::new("jarvis.reminders");
    fs::create_dir_all(dir.plugin_data(&id)).unwrap();
    fs::write(dir.plugin_data(&id).join("reminders.json"), "current").unwrap();
    let other = root.join("plugins").join("jarvis.reminders");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("reminders.json"), "other").unwrap();
    // A folder that holds a manifest is a plugin, whatever its name.
    let plugin = root.join("plugins").join("jarvis.echo");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(plugin.join("jarvis-plugin.toml"), "[plugin]").unwrap();

    dir.create().unwrap();

    assert_eq!(
        fs::read_to_string(dir.plugin_data(&id).join("reminders.json")).unwrap(),
        "current"
    );
    assert_eq!(
        fs::read_to_string(other.join("reminders.json")).unwrap(),
        "other"
    );
    assert!(plugin.join("jarvis-plugin.toml").is_file());
    assert!(!dir.plugin_data(&PluginId::new("jarvis.echo")).exists());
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
