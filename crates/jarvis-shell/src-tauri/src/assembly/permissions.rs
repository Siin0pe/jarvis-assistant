//! The permission gate, read from `permissions.toml` or, before it exists,
//! from the spec's defaults (ADR-0024), guarding Jarvis's data and
//! installation folders (ADR-0077).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context as _;
use jarvis_core::{EventBus, ObjectReader, OwnFolders, PermissionGate, ToolRegistry};
use jarvis_protocol::{Lang, PermissionSettings};
use jarvis_storage::{ConfigPermissions, DataDir, load_permissions};

use crate::builtin_plugins::PluginSources;
use crate::system_paths::{SystemPaths, default_protected_folders};

/// The permission gate, on `permissions.toml` or, before it exists, the
/// spec's defaults: each tool at its default permission, this system's
/// protected folders (ADR-0024). The data folder and the
/// installation's folders, `exe_dir` the folder of Jarvis's executable, are
/// refused whatever they say (ADR-0077).
pub(super) fn permission_gate(
    data: &DataDir,
    exe_dir: &Path,
    plugins: &PluginSources,
    bus: &EventBus,
    registry: &Arc<ToolRegistry>,
    language: Lang,
) -> anyhow::Result<PermissionGate> {
    let file = data.permissions_file();
    let settings = load_permissions(&file)
        .with_context(|| format!("permissions: cannot read {}", file.display()))?
        .unwrap_or_else(|| PermissionSettings {
            revision: 0,
            rules: Vec::new(),
            protected_folders: default_protected_folders(),
            forbidden_folders: Vec::new(),
        });
    let installation = installation_folders(exe_dir, plugins);
    let installation: Vec<String> = installation
        .iter()
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect();
    let installation: Vec<&str> = installation.iter().map(String::as_str).collect();
    let models = data.models_dir();
    let models = models.to_string_lossy();
    PermissionGate::new(
        bus.clone(),
        Arc::new(SystemPaths),
        Arc::new(ConfigPermissions::new(&file)),
        OwnFolders {
            data: &data.root().to_string_lossy(),
            models: &models,
            installation: &installation,
        },
        settings,
        language,
    )
    .map(|gate| gate.with_objects(Arc::clone(registry) as Arc<dyn ObjectReader>))
    .with_context(|| {
        format!(
            "permissions: {} cannot be used (a folder that cannot be resolved, or a rule \
             that is refused)",
            file.display()
        )
    })
}

/// The installation's folders (ADR-0077): the folder of Jarvis's executable,
/// where its programs and the plugins' servers are, the plugins' programs
/// folder when it is another one, and the folder of the plugins' manifests,
/// read at the next start. On Windows the resources are beside the
/// executable; in the Linux `AppImage` they are under `usr/lib`, so the
/// manifests' folder is named on its own.
pub(super) fn installation_folders(exe_dir: &Path, plugins: &PluginSources) -> Vec<PathBuf> {
    let mut folders = vec![exe_dir.to_path_buf()];
    let programs = &plugins.programs;
    if !programs.is_empty() && programs != exe_dir {
        folders.push(programs.clone());
    }
    folders.extend(plugins.manifests.iter().cloned());
    folders
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use jarvis_plugins::StdioLauncher;

    use super::*;

    #[test]
    fn the_installation_is_the_executable_folder_and_the_plugins_manifests() {
        let exe = Path::new("app");
        let plugins = PluginSources {
            manifests: Some(Path::new("app").join("res").join("plugins")),
            programs: exe.to_path_buf(),
            launcher: Arc::new(StdioLauncher),
        };
        assert_eq!(
            installation_folders(exe, &plugins),
            [exe.to_path_buf(), exe.join("res").join("plugins")]
        );
    }

    #[test]
    fn with_no_plugin_the_executable_folder_is_still_guarded() {
        let exe = Path::new("app");
        assert_eq!(
            installation_folders(exe, &PluginSources::none()),
            [exe.to_path_buf()]
        );
    }
}
