//! [`ConfigPermissions`]: records the permission settings in
//! `permissions.toml`, behind the protocol's [`PermissionStore`] port, for
//! the core's `PermissionGate` (JAR-8). The settings are read at start with
//! [`load_permissions`](crate::load_permissions).

use std::path::PathBuf;

use jarvis_protocol::{Decision, PermissionSettings, PermissionStore, StoreError};
use parking_lot::Mutex;
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};
use unicode_normalization::UnicodeNormalization;

use crate::StorageError;
use crate::config::{self, edit};

/// The `permissions.toml` of the data folder.
///
/// A record replaces the settings' keys and leaves the rest of the file as
/// it was, its comments included (ADR-0026). The records are made one at a
/// time: Windows refuses two renames over the same file at once
/// (`AGENTS.md`).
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
    /// A file Jarvis could not start from is refused, never overwritten.
    fn save(&self, settings: &PermissionSettings) -> Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        let storage_error = |err: StorageError| StoreError::Write(err.to_string());
        let toml_error = |err: toml_edit::TomlError| {
            StoreError::Write(format!("{}: {err}", self.path.display()))
        };
        // Read once: the text checked is the text edited.
        let text = config::read_text(&self.path).map_err(storage_error)?;
        if let Some(text) = &text {
            let read = config::parse_permissions(&self.path, text).map_err(storage_error)?;
            // A rule typed by hand that the start would refuse is kept for
            // the user to fix, not silently written over (JAR-197).
            for rule in &read.rules {
                let refused =
                    |why: String| StoreError::Write(format!("{}: {why}", self.path.display()));
                rule.check(None).map_err(|err| refused(err.to_string()))?;
                // The gate refuses an invalid glob at start too, a `deny` one
                // read in NFC, so it is read the same way here.
                if let Some(pattern) = &rule.pattern {
                    let pattern: String = match rule.effect {
                        Decision::Deny => pattern.nfc().collect(),
                        Decision::Allow | Decision::Ask => pattern.clone(),
                    };
                    // The error quotes the pattern, a path or an address,
                    // and this message is logged: the tool alone is named.
                    if globset::Glob::new(&pattern).is_err() {
                        return Err(refused(format!("rule for {}: invalid glob", rule.tool)));
                    }
                }
            }
        }
        let mut document: DocumentMut = text.unwrap_or_default().parse().map_err(toml_error)?;
        let fresh: DocumentMut = toml::to_string(settings)
            .map_err(|err| StoreError::Write(err.to_string()))?
            .parse()
            .map_err(toml_error)?;
        for (key, item) in fresh.iter() {
            // Each value is edited in place, element by element for a list:
            // the key and every element the file still holds keep their
            // comments (JAR-245).
            let slot = document
                .as_table_mut()
                .entry(key)
                .or_insert_with(|| item.clone());
            merge_item(slot, item);
        }
        config::write_text(&self.path, &document.to_string()).map_err(storage_error)
    }
}

/// Writes `next` over `slot`, keeping the comments of the file: a value
/// keeps its decor, a list keeps each element it still holds, and an array
/// of tables keeps each rule's table, and the comments inside it.
fn merge_item(slot: &mut Item, next: &Item) {
    match (slot, next) {
        (Item::ArrayOfTables(old), Item::ArrayOfTables(next)) => merge_rules(old, next),
        (Item::Value(Value::Array(old)), Item::Value(Value::Array(next))) => merge_list(old, next),
        (Item::Value(old), Item::Value(next)) => edit::replace_value(old, next),
        (slot, next) => *slot = next.clone(),
    }
}

/// The rules `next` holds, in its order: a rule the file already holds keeps
/// its table, updated field by field, so the comment written inside it
/// stays; only a rule the file does not hold is written as it is.
fn merge_rules(old: &mut ArrayOfTables, next: &ArrayOfTables) {
    let mut unused: Vec<Option<Table>> = old.iter().cloned().map(Some).collect();
    let mut merged = ArrayOfTables::new();
    for next_table in next.iter() {
        // A rule whose fields did not change first, so an edited rule does
        // not take the table (and the comment) of another one for the same
        // tool; then one for the same tool, whose fields change.
        let unchanged = unused.iter().position(|candidate| {
            candidate
                .as_ref()
                .is_some_and(|table| same_rule(table, next_table))
        });
        let same_tool = || {
            unused.iter().position(|candidate| {
                candidate
                    .as_ref()
                    .is_some_and(|table| field(table, "tool") == field(next_table, "tool"))
            })
        };
        match unchanged
            .or_else(same_tool)
            .and_then(|index| unused[index].take())
        {
            Some(mut table) => {
                write_rule_fields(&mut table, next_table);
                merged.push(table);
            }
            None => merged.push(next_table.clone()),
        }
    }
    *old = merged;
}

/// The rule's `key` as text; `None` when the file leaves it out.
fn field<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key).and_then(Item::as_str)
}

/// Whether two rule tables hold the same fields.
fn same_rule(a: &Table, b: &Table) -> bool {
    ["tool", "argument", "pattern", "effect"]
        .iter()
        .all(|key| field(a, key) == field(b, key))
}

/// Writes the fields of `next` into `table`, keeping the comment above each
/// field the table already holds, and removing the fields `next` leaves out.
fn write_rule_fields(table: &mut Table, next: &Table) {
    let stale: Vec<String> = table
        .iter()
        .map(|(key, _)| key.to_owned())
        .filter(|key| !next.contains_key(key))
        .collect();
    for key in stale {
        table.remove(&key);
    }
    for (key, item) in next.iter() {
        match item {
            Item::Value(value) => edit::set_value(table, key, value.clone()),
            other => {
                table.insert(key, other.clone());
            }
        }
    }
}

/// The values `next` holds, in its order: a value the file already holds
/// keeps its own decor (the comment above it), and only a new one is written
/// as it is.
fn merge_list(old: &mut Array, next: &Array) {
    let mut unused: Vec<Option<Value>> = old.iter().cloned().map(Some).collect();
    let mut merged = old.clone();
    merged.clear();
    for next_value in next.iter() {
        let found = unused.iter().position(|candidate| {
            candidate
                .as_ref()
                .is_some_and(|value| value.as_str() == next_value.as_str())
        });
        match found.and_then(|index| unused[index].take()) {
            Some(kept) => merged.push(kept),
            None => merged.push(next_value.clone()),
        }
    }
    *old = merged;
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
            forbidden_folders: Vec::new(),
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
        std::fs::write(
            &path,
            "revision = 0\nvalidation = \"sensitive\"\nrules = []\nprotectedFolders = []\n",
        )
        .unwrap();
        ConfigPermissions::new(&path).save(&settings(1)).unwrap();
        assert_eq!(load_permissions(&path).unwrap(), Some(settings(1)));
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
}
