//! [`ConfigPermissions`]: reads and records the permission settings in
//! `permissions.toml`, behind the protocol's [`PermissionStore`] port, for
//! the core's `PermissionGate`. The settings are read at start with
//! [`load_permissions`].

use std::path::{Path, PathBuf};

use jarvis_protocol::{Decision, PermissionSettings, PermissionStore, StoreError};
use parking_lot::Mutex;
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};
use unicode_normalization::UnicodeNormalization;

use crate::config::edit;
use crate::error::{Result, StorageError};
use crate::toml_file;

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

/// Reads `permissions.toml`; `None` when the file does not exist yet, so the
/// permission gate applies its defaults.
///
/// # Errors
///
/// [`StorageError::Io`] when the file cannot be read, and
/// [`StorageError::TomlRead`] when it does not match [`PermissionSettings`].
pub fn load_permissions(path: &Path) -> Result<Option<PermissionSettings>> {
    toml_file::read_text(path)?
        .map(|text| parse_permissions(path, &text))
        .transpose()
}

/// A key of `permissions.toml` that each tool's permission replaces
/// (ADR-0084): read without error and ignored, and removed by the next
/// record.
const DROPPED_KEY: &str = "validation";

/// Parses `text`, the content of `permissions.toml` at `path`. A file
/// without `forbiddenFolders` reads it as empty, one without
/// `folderDeletion` as off (ADR-0130), and [`DROPPED_KEY`] is ignored. Any
/// other missing key, or an unknown one, is still an error
/// (`PermissionSettings` requires every field on the wire).
fn parse_permissions(path: &Path, text: &str) -> Result<PermissionSettings> {
    let mut table: toml::Table = toml_file::parse(path, text)?;
    table.remove(DROPPED_KEY);
    table
        .entry("forbiddenFolders")
        .or_insert_with(|| toml::Value::Array(Vec::new()));
    table
        .entry("folderDeletion")
        .or_insert(toml::Value::Boolean(false));
    table
        .try_into()
        .map_err(|source| StorageError::toml_read(path, text, source))
}

impl PermissionStore for ConfigPermissions {
    /// A file Jarvis could not start from is refused, never overwritten.
    fn save(&self, settings: &PermissionSettings) -> std::result::Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        let storage_error = |err: StorageError| StoreError::Write(err.to_string());
        let toml_error = |err: toml_edit::TomlError| {
            StoreError::Write(format!("{}: {err}", self.path.display()))
        };
        // Read once: the text checked is the text edited.
        let text = toml_file::read_text(&self.path).map_err(storage_error)?;
        if let Some(text) = &text {
            let read = parse_permissions(&self.path, text).map_err(storage_error)?;
            // A rule typed by hand that the start would refuse is kept for
            // the user to fix, not silently written over.
            for rule in &read.rules {
                let refused =
                    |why: String| StoreError::Write(format!("{}: {why}", self.path.display()));
                rule.check().map_err(|err| refused(err.to_string()))?;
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
            // comments.
            let slot = document
                .as_table_mut()
                .entry(key)
                .or_insert_with(|| item.clone());
            merge_item(slot, item);
        }
        document.as_table_mut().remove(DROPPED_KEY);
        toml_file::write_text(&self.path, &document.to_string()).map_err(storage_error)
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
    for next_table in next {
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
    for (key, item) in next {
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
    for next_value in next {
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
mod tests;
