//! The permission gate's state: what a review reads, as one snapshot, and
//! the protected folders it is built with.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use jarvis_protocol::{PermissionSettings, PluginId, ToolCall, ToolPolicy};

use super::assess;
use super::ports::PathResolver;
use super::rules::Rules;

/// What a review reads, as one immutable snapshot: it never sees settings
/// half changed.
#[derive(Debug, Clone)]
pub(super) struct State {
    pub(super) settings: PermissionSettings,
    /// The settings' rules, compiled.
    pub(super) rules: Rules,
    /// The protected folders, canonical, the data folder included.
    pub(super) protected: Vec<PathBuf>,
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

/// The canonical `folders`, with the data folder. Blocking: it resolves
/// paths on the file system.
pub(super) fn protected_folders(
    resolver: &dyn PathResolver,
    data_dir: &Path,
    folders: &[String],
) -> std::io::Result<Vec<PathBuf>> {
    let mut folders = folders
        .iter()
        .map(|folder| resolver.canonicalize(folder).map(PathBuf::from))
        .collect::<std::io::Result<Vec<_>>>()?;
    if !folders.iter().any(|folder| folder == data_dir) {
        folders.push(data_dir.to_path_buf());
    }
    Ok(folders)
}
