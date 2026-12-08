//! `ConfigPermissions` refuses a hand-edited file the start would refuse,
//! and keeps the comments of the file it records into (JAR-212).

use std::fs;

use jarvis_protocol::{
    Decision, PermissionRule, PermissionSettings, PermissionStore, ValidationMode,
};
use jarvis_storage::ConfigPermissions;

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
        forbidden_folders: Vec::new(),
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
fn a_file_with_an_unknown_validation_mode_is_refused_and_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let typed = fs::read_to_string(&path)
        .unwrap()
        .replace("\"sensitive\"", "\"sometimes\"");
    fs::write(&path, &typed).unwrap();

    assert!(store.save(&settings(2)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), typed);
}

#[test]
fn a_rule_with_a_blank_pattern_is_refused_and_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let typed = "revision = 1\nvalidation = \"sensitive\"\nprotectedFolders = []\n\
                 [[rules]]\ntool = \"files.delete\"\nargument = \"/path\"\n\
                 pattern = \"   \"\neffect = \"allow\"\n";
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
