//! What `permissions.toml` may hold, older forms included, and what each
//! reads as (ADR-0161). A rule on one value (`argument`, `pattern`) is no
//! longer applied: a `deny` becomes one on the whole tool, so it never gets
//! looser, and an `allow` is left out, so it never gets wider.

use std::collections::BTreeSet;
use std::path::Path;

use jarvis_protocol::{Decision, PermissionRule, PermissionSettings};
use serde::Deserialize;

use crate::error::{Result, StorageError};
use crate::toml_file;

/// A key of `permissions.toml` that each tool's permission replaces
/// (ADR-0084): read without error and ignored, and removed by the next
/// record.
pub(super) const DROPPED_KEY: &str = "validation";

/// What `permissions.toml` reads as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPermissions {
    /// The settings the permission gate applies.
    pub settings: PermissionSettings,
    /// The rules on one value the file still holds.
    pub value_rules: ValueRules,
}

/// The tools whose rules on one value the file still holds, by what became
/// of them. Their names only: a value is a path or an address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueRules {
    /// Tools a `deny` on a value now refuses whole.
    pub blocked: BTreeSet<String>,
    /// Tools whose `allow` on a value is ignored.
    pub ignored: BTreeSet<String>,
}

/// The file's shape: [`PermissionSettings`] with rules that may be on a
/// value.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FileSettings {
    revision: u32,
    rules: Vec<FileRule>,
    protected_folders: Vec<String>,
    forbidden_folders: Vec<String>,
    folder_deletion: bool,
}

/// A rule as the file may hold it. `argument` and `pattern` are read for
/// their presence alone, whatever their value: either one makes the rule one
/// on a value.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRule {
    tool: String,
    argument: Option<toml::Value>,
    pattern: Option<toml::Value>,
    effect: Decision,
}

/// Parses `text`, the content of `permissions.toml` at `path`. A file
/// without `forbiddenFolders` reads it as empty, one without
/// `folderDeletion` as off (ADR-0130), and [`DROPPED_KEY`] is ignored. Any
/// other missing key, or an unknown one, is still an error.
///
/// # Errors
///
/// [`StorageError::TomlRead`] when the text does not match the file's shape,
/// and [`StorageError::AskOnValue`] for an `ask` rule on a value.
pub(super) fn parse(path: &Path, text: &str) -> Result<StoredPermissions> {
    let mut table: toml::Table = toml_file::parse(path, text)?;
    table.remove(DROPPED_KEY);
    table
        .entry("forbiddenFolders")
        .or_insert_with(|| toml::Value::Array(Vec::new()));
    table
        .entry("folderDeletion")
        .or_insert(toml::Value::Boolean(false));
    let file: FileSettings = table
        .try_into()
        .map_err(|source| StorageError::toml_read(path, text, source))?;

    let mut rules = Vec::with_capacity(file.rules.len());
    let mut value_rules = ValueRules::default();
    for rule in file.rules {
        let FileRule {
            tool,
            argument,
            pattern,
            effect,
        } = rule;
        if argument.is_none() && pattern.is_none() {
            rules.push(PermissionRule { tool, effect });
            continue;
        }
        match effect {
            Decision::Deny => value_rules.blocked.insert(tool),
            Decision::Allow => value_rules.ignored.insert(tool),
            // A tool is asked as a whole or not at all (ADR-0084): the file
            // is left for the user to fix.
            Decision::Ask => {
                return Err(StorageError::AskOnValue {
                    path: path.to_path_buf(),
                    tool,
                });
            }
        };
    }
    for tool in &value_rules.blocked {
        let never = PermissionRule {
            tool: tool.clone(), // the report keeps the name
            effect: Decision::Deny,
        };
        if !rules.contains(&never) {
            rules.push(never);
        }
    }

    Ok(StoredPermissions {
        settings: PermissionSettings {
            revision: file.revision,
            rules,
            protected_folders: file.protected_folders,
            forbidden_folders: file.forbidden_folders,
            folder_deletion: file.folder_deletion,
        },
        value_rules,
    })
}
