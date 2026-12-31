//! Tests of `permissions.toml`: the settings read back, a record that keeps
//! the file's comments, the hand-edited files a record refuses, and what a
//! rule on one value of an older file reads as.

use std::collections::BTreeSet;

use jarvis_protocol::{Decision, PermissionRule};

use super::{
    ConfigPermissions, PermissionSettings, PermissionStore, Result, StorageError, StoreError,
    StoredPermissions, ValueRules, load_permissions,
};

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

/// What a file holding no rule on a value reads as.
fn stored(settings: PermissionSettings) -> StoredPermissions {
    StoredPermissions {
        settings,
        value_rules: ValueRules::default(),
    }
}

#[test]
fn saves_the_settings() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(3)).unwrap();
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(settings(3))));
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
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(settings(2))));
}

#[test]
fn a_record_keeps_a_comment_inside_a_rule() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let store = ConfigPermissions::new(&path);
    store.save(&settings(1)).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    let typed = saved.replacen("effect = ", "# never touch my drafts\neffect = ", 1);
    assert_ne!(typed, saved);
    std::fs::write(&path, &typed).unwrap();

    store.save(&settings(2)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# never touch my drafts\neffect = "),
        "{text}"
    );
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(settings(2))));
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
        saved.replacen("effect = ", "# never touch my drafts\neffect = ", 1),
    )
    .unwrap();
    let mut grown = settings(2);
    grown.rules.push(PermissionRule {
        tool: "mail.send".to_owned(),
        effect: Decision::Deny,
    });

    store.save(&grown).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# never touch my drafts\neffect = "),
        "{text}"
    );
    assert!(text.contains("tool = \"mail.send\""), "{text}");
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(grown)));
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
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(settings(2))));
}

#[test]
fn a_file_saved_before_forbidden_folders_is_recorded_over() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    std::fs::write(&path, "revision = 0\nrules = []\nprotectedFolders = []\n").unwrap();
    // Written before the switch of ADR-0130: off, never an error.
    let read = load_permissions(&path).unwrap().unwrap();
    assert!(!read.settings.folder_deletion);
    ConfigPermissions::new(&path).save(&settings(1)).unwrap();
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(settings(1))));
}

#[test]
fn a_validation_key_is_read_ignored_and_removed_by_the_next_record() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let text = "revision = 1\nvalidation = \"off\"\nrules = []\n\
                protectedFolders = []\nforbiddenFolders = []\n";
    std::fs::write(&path, text).unwrap();
    let read = load_permissions(&path).unwrap().unwrap().settings;
    assert_eq!(read.revision, 1);
    assert!(read.rules.is_empty(), "{read:?}");
    ConfigPermissions::new(&path).save(&settings(2)).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("validation"), "{saved}");
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(settings(2))));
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
    for (from, to) in [
        ("\"files.delete\"", "\" files.delete\""),
        ("\"mail.send\"", "\"mail.send \""),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        let store = ConfigPermissions::new(&path);
        store.save(&two_rules()).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        let typed = saved.replace(from, to);
        assert_ne!(typed, saved);
        std::fs::write(&path, &typed).unwrap();
        let err = store.save(&settings(2)).unwrap_err().to_string();
        assert!(err.contains("tool's name"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), typed);
    }
}

/// `settings(1)` with a second rule, `mail.send` set to « Jamais ».
fn two_rules() -> PermissionSettings {
    let mut two = settings(1);
    two.rules.push(never("mail.send"));
    two
}

fn never(tool: &str) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        effect: Decision::Deny,
    }
}

/// A `permissions.toml` holding `rules`, written as an older Jarvis or a
/// hand wrote them, and what it reads as.
fn read_rules(rules: &str) -> Result<StoredPermissions> {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let text = format!("revision = 1\nprotectedFolders = []\n{rules}");
    std::fs::write(&path, &text).unwrap();
    let read = load_permissions(&path);
    // Reading writes nothing.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    read.map(Option::unwrap)
}

/// One `[[rules]]` table of `tool`, `fields` as typed.
fn table(tool: &str, effect: &str, fields: &str) -> String {
    format!("[[rules]]\ntool = \"{tool}\"\neffect = \"{effect}\"\n{fields}\n")
}

fn names(tools: &[&str]) -> BTreeSet<String> {
    tools.iter().map(|&tool| tool.to_owned()).collect()
}

/// A rule on a value, well written or not.
const ON_A_VALUE: [&str; 7] = [
    "argument = \"/to\"\npattern = \"*@exemple.fr\"",
    // Incomplete.
    "argument = \"/to\"",
    "pattern = \"*@exemple.fr\"",
    // A glob, a blank pattern and a pointer that never matched.
    "argument = \"/to\"\npattern = \"[unclosed\"",
    "argument = \"/to\"\npattern = \"  \"",
    "argument = \"to\"\npattern = \"x\"",
    // Not even strings.
    "argument = 3\npattern = [\"x\"]",
];

#[test]
fn a_deny_on_a_value_however_it_is_written_blocks_the_whole_tool() {
    for fields in ON_A_VALUE {
        let read = read_rules(&table("mail.send", "deny", fields)).unwrap();
        assert_eq!(read.settings.rules, [never("mail.send")], "{fields}");
        assert_eq!(read.value_rules.blocked, names(&["mail.send"]), "{fields}");
        assert_eq!(read.value_rules.ignored, names(&[]), "{fields}");
    }
}

#[test]
fn a_deny_on_a_value_never_loosens_the_tool_s_own_permission() {
    let on_a_value = table("mail.send", "deny", ON_A_VALUE[0]);
    // Beside « Toujours »: « Jamais » too, which wins.
    let beside_allow = table("mail.send", "allow", "") + &on_a_value;
    let read = read_rules(&beside_allow).unwrap();
    let allow = PermissionRule {
        tool: "mail.send".to_owned(),
        effect: Decision::Allow,
    };
    assert_eq!(read.settings.rules, [allow, never("mail.send")]);
    // Beside « Jamais », and twice on a value: one « Jamais ».
    let thrice = on_a_value.clone() + &table("mail.send", "deny", "") + &on_a_value;
    let read = read_rules(&thrice).unwrap();
    assert_eq!(read.settings.rules, [never("mail.send")]);
    assert_eq!(read.value_rules.blocked, names(&["mail.send"]));
}

#[test]
fn a_deny_on_a_value_of_a_mistyped_tool_still_stops_the_start() {
    // Converted as written: the gate refuses a rule that names no tool,
    // where a « Jamais » on « mail.send » followed by a space matches nothing.
    let read = read_rules(&table("mail.send ", "deny", ON_A_VALUE[0])).unwrap();
    assert_eq!(read.settings.rules, [never("mail.send ")]);
    assert!(read.settings.rules[0].check().is_err());
}

#[test]
fn a_mistyped_key_of_a_rule_is_still_an_error() {
    // Read as a rule on the whole tool, an « allow » would get wider.
    for effect in ["allow", "deny"] {
        let typed = table("mail.send", effect, "argumnet = \"/to\"");
        let err = read_rules(&typed).unwrap_err();
        assert!(matches!(err, StorageError::TomlRead { .. }), "{err}");
    }
}

#[test]
fn an_allow_on_a_value_is_ignored_and_never_allows_the_whole_tool() {
    for fields in ON_A_VALUE {
        let read = read_rules(&table("mail.send", "allow", fields)).unwrap();
        assert_eq!(read.settings.rules, [], "{fields}");
        assert_eq!(read.value_rules.ignored, names(&["mail.send"]), "{fields}");
        assert_eq!(read.value_rules.blocked, names(&[]), "{fields}");
    }
}

#[test]
fn an_ask_on_a_value_is_refused_naming_the_tool_alone() {
    for fields in ON_A_VALUE {
        let err = read_rules(&table("mail.send", "ask", fields)).unwrap_err();
        assert!(matches!(err, StorageError::AskOnValue { .. }), "{err}");
        let said = err.to_string();
        assert!(said.contains("mail.send"), "{said}");
        assert!(said.contains("covers a whole tool"), "{said}");
        assert!(!said.contains("exemple"), "{said}");
    }
}

#[test]
fn the_next_record_rewrites_a_converted_rule_and_keeps_its_comment() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let typed = "revision = 1\nprotectedFolders = []\nforbiddenFolders = []\n\n\
                 # Never write to them.\n[[rules]]\ntool = \"mail.send\"\n\
                 argument = \"/to\"\npattern = \"*@exemple.fr\"\n\
                 # Not even once.\neffect = \"deny\"\n";
    std::fs::write(&path, typed).unwrap();
    let read = load_permissions(&path).unwrap().unwrap().settings;

    ConfigPermissions::new(&path).save(&read).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("argument"), "{text}");
    assert!(!text.contains("pattern"), "{text}");
    assert!(text.contains("# Never write to them.\n[[rules]]"), "{text}");
    assert!(text.contains("# Not even once.\neffect = "), "{text}");
    assert_eq!(load_permissions(&path).unwrap(), Some(stored(read)));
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
fn a_converted_deny_takes_the_comment_of_no_other_rule() {
    // Before the `deny`: an `allow` on a value of the same tool, then a
    // `deny` whose value is no string.
    for (before, kept) in [
        (
            table("mail.send", "allow", ON_A_VALUE[0]),
            table("mail.send", "deny", ON_A_VALUE[0]),
        ),
        (
            table("mail.send", "deny", "argument = 3"),
            table("mail.send", "deny", ""),
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        let typed = format!(
            "revision = 1\nprotectedFolders = []\nforbiddenFolders = []\n\n\
             # Dropped.\n{before}# Kept.\n{kept}"
        );
        std::fs::write(&path, typed).unwrap();
        let read = load_permissions(&path).unwrap().unwrap().settings;

        ConfigPermissions::new(&path).save(&read).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Kept.\n[[rules]]"), "{text}");
        assert!(!text.contains("# Dropped."), "{text}");
    }
}

#[test]
fn an_allow_set_in_the_settings_takes_no_comment_of_an_ignored_one() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let typed = format!(
        "revision = 1\nprotectedFolders = []\nforbiddenFolders = []\n\n\
         # Kept.\n{}# Dropped.\n{}",
        table("mail.send", "ask", ""),
        table("mail.send", "allow", ON_A_VALUE[0]),
    );
    std::fs::write(&path, typed).unwrap();
    let mut read = load_permissions(&path).unwrap().unwrap().settings;
    read.rules = vec![PermissionRule {
        tool: "mail.send".to_owned(),
        effect: Decision::Allow,
    }];

    ConfigPermissions::new(&path).save(&read).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# Kept.\n[[rules]]"), "{text}");
    assert!(!text.contains("# Dropped."), "{text}");
}

#[test]
fn a_permissions_file_without_forbidden_folders_reads_as_empty() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    std::fs::write(&path, "revision = 1\nrules = []\nprotectedFolders = []\n").unwrap();
    let settings = load_permissions(&path).unwrap().unwrap().settings;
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
/// A `permissions.toml` saved by the previous version (its `validation` key,
/// rules named after the tools) keeps every rule as it was recorded.
#[test]
fn rules_of_an_older_file_keep_their_effect() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let old = "revision = 6\nvalidation = \"sensitive\"\nprotectedFolders = []\n\
               forbiddenFolders = []\nfolderDeletion = false\n\n\
               [[rules]]\ntool = \"files.delete\"\neffect = \"allow\"\n\n\
               [[rules]]\ntool = \"mail.send\"\neffect = \"deny\"\n\n\
               [[rules]]\ntool = \"notes.remove\"\neffect = \"ask\"\n";
    std::fs::write(&path, old).unwrap();
    let read = load_permissions(&path).unwrap().unwrap();
    assert_eq!(
        read.settings.rules,
        [
            PermissionRule {
                tool: "files.delete".to_owned(),
                effect: Decision::Allow,
            },
            PermissionRule {
                tool: "mail.send".to_owned(),
                effect: Decision::Deny,
            },
            PermissionRule {
                tool: "notes.remove".to_owned(),
                effect: Decision::Ask,
            },
        ]
    );
    assert_eq!(read.value_rules, ValueRules::default());
}
