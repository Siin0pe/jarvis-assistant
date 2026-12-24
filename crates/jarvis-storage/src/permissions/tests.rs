//! Tests of `permissions.toml`: the settings read back, a record that keeps
//! the file's comments, and the hand-edited files a record refuses.

use jarvis_protocol::{Decision, PermissionRule};

use super::*;

fn settings(revision: u32) -> PermissionSettings {
    PermissionSettings {
        revision,
        rules: vec![PermissionRule {
            tool: "files.delete".to_owned(),
            argument: Some("/path".to_owned()),
            pattern: Some("C:\\Users\\me\\Drafts\\*".to_owned()),
            effect: Decision::Allow,
        }],
        protected_folders: vec!["C:\\Windows".to_owned()],
        forbidden_folders: Vec::new(),
        folder_deletion: false,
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
fn a_record_keeps_the_comments_of_the_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let commented = format!(
        "# My rules: ask before anything.\n{}",
        std::fs::read_to_string(&path).unwrap()
    );
    std::fs::write(&path, commented).unwrap();
    store.save(&settings(2)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("# My rules: ask before anything.\n"),
        "{text}"
    );
    assert_eq!(load_permissions(&path).unwrap(), Some(settings(2)));
}

#[test]
fn a_record_keeps_a_comment_inside_a_rule() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    let typed = saved.replacen("pattern = ", "# never touch my drafts\npattern = ", 1);
    assert_ne!(typed, saved);
    std::fs::write(&path, &typed).unwrap();

    store.save(&settings(2)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# never touch my drafts\npattern = "),
        "{text}"
    );
    assert_eq!(load_permissions(&path).unwrap(), Some(settings(2)));
}

#[test]
fn a_rule_added_keeps_the_comments_of_the_ones_before_it() {
    // « Always allow » appends a rule and saves the whole list.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        saved.replacen("pattern = ", "# never touch my drafts\npattern = ", 1),
    )
    .unwrap();
    let mut grown = settings(2);
    grown.rules.push(PermissionRule {
        tool: "mail.send".to_owned(),
        argument: Some("/to".to_owned()),
        pattern: Some("*@exemple.fr".to_owned()),
        effect: Decision::Deny,
    });

    store.save(&grown).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# never touch my drafts\npattern = "),
        "{text}"
    );
    assert!(text.contains("tool = \"mail.send\""), "{text}");
    assert_eq!(load_permissions(&path).unwrap(), Some(grown));
}

#[test]
fn a_record_keeps_a_comment_inside_a_folder_list() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    let line = "protectedFolders = ['C:\\Windows']";
    assert!(saved.contains(line), "{saved}");
    let typed = saved.replace(
        line,
        "protectedFolders = [\n  # system folders\n  'C:\\Windows',\n]",
    );
    std::fs::write(&path, &typed).unwrap();

    store.save(&settings(2)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# system folders\n"), "{text}");
    assert_eq!(load_permissions(&path).unwrap(), Some(settings(2)));
}

#[test]
fn a_file_saved_before_forbidden_folders_is_recorded_over() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    std::fs::write(&path, "revision = 0\nrules = []\nprotectedFolders = []\n").unwrap();
    // Written before the switch of ADR-0130: off, never an error.
    let read = load_permissions(&path).unwrap().unwrap();
    assert!(!read.folder_deletion);
    ConfigPermissions::new(&path).save(&settings(1)).unwrap();
    assert_eq!(load_permissions(&path).unwrap(), Some(settings(1)));
}

#[test]
fn a_validation_key_is_read_ignored_and_removed_by_the_next_record() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let text = "revision = 1\nvalidation = \"off\"\nrules = []\n\
                protectedFolders = []\nforbiddenFolders = []\n";
    std::fs::write(&path, text).unwrap();
    let read = load_permissions(&path).unwrap().unwrap();
    assert_eq!(read.revision, 1);
    assert!(read.rules.is_empty(), "{read:?}");
    ConfigPermissions::new(&path).save(&settings(2)).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("validation"), "{saved}");
    assert_eq!(load_permissions(&path).unwrap(), Some(settings(2)));
}

#[test]
fn an_unreadable_file_is_an_error_and_is_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    std::fs::write(&path, "revision = \"one\"\n").unwrap();
    let err = ConfigPermissions::new(&path)
        .save(&settings(0))
        .unwrap_err();
    assert!(matches!(err, StoreError::Write(_)), "{err}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "revision = \"one\"\n"
    );
}

#[test]
fn a_rule_typed_by_hand_that_cannot_match_is_kept_not_written_over() {
    // The first rule of the file or the second: each one is checked.
    for (from, to, tool) in [
        ("\"/path\"", "\"path\"", "files.delete"),
        ("\"/to\"", "\"to\"", "mail.send"),
        ("*@exemple.fr", "[unclosed", "mail.send"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        let store = ConfigPermissions::new(&path);
        store.save(&two_rules("*@exemple.fr")).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        let typed = saved.replace(from, to);
        assert_ne!(typed, saved);
        std::fs::write(&path, &typed).unwrap();
        let err = store.save(&settings(2)).unwrap_err().to_string();
        assert!(err.contains(tool), "{err}");
        // Logged: never what the user wrote in the pattern.
        assert!(!err.contains("[unclosed"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), typed);
    }
}

/// `settings(1)` with a second rule, a `deny` on a mail's recipient.
fn two_rules(recipient: &str) -> PermissionSettings {
    let mut two = settings(1);
    two.rules.push(PermissionRule {
        tool: "mail.send".to_owned(),
        argument: Some("/to".to_owned()),
        pattern: Some(recipient.to_owned()),
        effect: Decision::Deny,
    });
    two
}

#[test]
fn a_deny_glob_the_gate_reads_in_nfc_does_not_stop_a_save() {
    let temp = tempfile::tempdir().unwrap();
    let store = ConfigPermissions::new(temp.path().join("permissions.toml"));
    // `[f-é]` typed decomposed: a valid range once composed.
    let settings = two_rules("[f-e\u{301}]*");
    store.save(&settings).unwrap();
    store.save(&settings).unwrap();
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

#[test]
fn a_permissions_file_without_forbidden_folders_reads_as_empty() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    std::fs::write(&path, "revision = 1\nrules = []\nprotectedFolders = []\n").unwrap();
    let settings = load_permissions(&path).unwrap().unwrap();
    assert_eq!(settings.forbidden_folders, Vec::<String>::new());
    // Another missing key is still an error.
    std::fs::write(&path, "revision = 1\nprotectedFolders = []\n").unwrap();
    assert!(load_permissions(&path).is_err());
}

#[test]
fn a_missing_permissions_file_is_none() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    assert_eq!(load_permissions(&path).unwrap(), None);
}
