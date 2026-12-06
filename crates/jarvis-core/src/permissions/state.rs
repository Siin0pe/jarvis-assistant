//! The permission gate's state: what a review reads, as one snapshot, and
//! the protected folders it is built with.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;

use jarvis_protocol::{PermissionSettings, PluginId, ToolCall, ToolPolicy};

use super::assess::{self, FolderKey};
use super::ports::PathResolver;
use super::rules::Rules;

/// What a review reads, as one immutable snapshot: it never sees settings
/// half changed.
#[derive(Debug, Clone)]
pub(super) struct State {
    pub(super) settings: PermissionSettings,
    /// The settings' rules, compiled.
    pub(super) rules: Rules,
    /// The settings' folder lists, canonical and folded once.
    pub(super) folders: FolderKeys,
    /// The tools of the enabled plugins.
    pub(super) policies: HashMap<(PluginId, String), ToolPolicy>,
}

impl State {
    /// The policy of `call`'s tool: the core's own, the manifest's, or the
    /// one of a tool no manifest describes.
    pub(super) fn policy(&self, call: &ToolCall) -> Cow<'_, ToolPolicy> {
        if assess::is_core(call) {
            return Cow::Owned(assess::core_policy(&call.tool));
        }
        self.policies
            .get(&(call.plugin_id.clone(), call.tool.clone()))
            .map_or_else(
                || Cow::Owned(assess::unknown_policy(&call.tool)),
                Cow::Borrowed,
            )
    }
}

/// The folder lists of the settings, canonical and folded: built when the
/// settings change, so that a call folds only its own path.
#[derive(Debug, Clone)]
pub(super) struct FolderKeys {
    /// The protected folders: asked. The data folder is not one of them: it
    /// is refused, never asked (ADR-0028).
    pub(super) protected: Vec<FolderKey>,
    /// The folders the user forbids: refused, never asked.
    pub(super) forbidden: Vec<FolderKey>,
}

impl FolderKeys {
    /// The keys of `settings`' lists. Blocking: it resolves paths on the
    /// file system.
    pub(super) fn of(
        resolver: &dyn PathResolver,
        settings: &PermissionSettings,
    ) -> std::io::Result<Self> {
        Ok(Self {
            protected: keys(resolver, &settings.protected_folders)?,
            forbidden: keys(resolver, &settings.forbidden_folders)?,
        })
    }
}

/// The keys of `folders`, canonical and folded.
fn keys(resolver: &dyn PathResolver, folders: &[String]) -> std::io::Result<Vec<FolderKey>> {
    folders
        .iter()
        .map(|folder| {
            resolver
                .canonicalize(folder)
                .map(|canonical| FolderKey::new(Path::new(&canonical)))
        })
        .collect()
}
