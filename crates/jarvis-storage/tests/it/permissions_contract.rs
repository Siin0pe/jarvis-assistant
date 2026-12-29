//! `ConfigPermissions` refuses a hand-edited file the start would refuse,
//! and keeps the comments of the file it records into.

use std::fs;

use jarvis_protocol::{Decision, PermissionRule, PermissionSettings, PermissionStore};
use jarvis_storage::ConfigPermissions;

fn settings(revision: u32) -> PermissionSettings {
    PermissionSettings {
        revision,
        rules: vec![PermissionRule {
            tool: "files.delete".to_owned(),
            effect: Decision::Allow,
        }],
        protected_folders: vec!["C:\\Windows".to_owned()],
        forbidden_folders: Vec::new(),
        folder_deletion: false,
    }
}

#[test]
fn a_file_with_an_unknown_key_is_refused_and_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let typed = format!("extra = true\n{}", fs::read_to_string(&path).unwrap());
    fs::write(&path, &typed).unwrap();

    assert!(store.save(&settings(2)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), typed);
}

#[test]
fn a_file_with_an_unknown_effect_is_refused_and_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let typed = fs::read_to_string(&path)
        .unwrap()
        .replace("\"allow\"", "\"sometimes\"");
    fs::write(&path, &typed).unwrap();

    assert!(store.save(&settings(2)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), typed);
}

#[test]
fn an_ask_rule_on_a_value_is_refused_and_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let typed = "revision = 1\nprotectedFolders = []\n\
                 [[rules]]\ntool = \"files.delete\"\nargument = \"/path\"\n\
                 pattern = \"C:\\\\Users\\\\me\\\\*\"\neffect = \"ask\"\n";
    fs::write(&path, typed).unwrap();

    let err = ConfigPermissions::new(&path)
        .save(&settings(2))
        .unwrap_err();
    assert!(err.to_string().contains("files.delete"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), typed);
}

#[test]
fn a_comment_above_a_recorded_key_is_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let comment = fs::read_to_string(&path).unwrap().replacen(
        "revision = 1",
        "# Rules version\nrevision = 1",
        1,
    );
    fs::write(&path, comment).unwrap();

    store.save(&settings(2)).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("# Rules version\nrevision = 2"), "{text}");
}
