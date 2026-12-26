//! The permission gate, read from `permissions.toml` or, before it exists,
//! from the spec's defaults (ADR-0024), guarding Jarvis's data and
//! installation folders (ADR-0077).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context as _;
use jarvis_core::{Delivery, EventBus, ObjectReader, OwnFolders, PermissionGate, ToolRegistry};
use jarvis_protocol::{Lang, NoticeLevel, PermissionSettings};
use jarvis_storage::{ConfigPermissions, DataDir, ValueRules, load_permissions};

use crate::builtin_plugins::PluginSources;
use crate::system_paths::{SystemPaths, default_protected_folders};

/// The permission gate, on `permissions.toml` or, before it exists, the
/// spec's defaults: each tool at its default permission, this system's
/// protected folders (ADR-0024). The data folder and the
/// installation's folders, `exe_dir` the folder of Jarvis's executable, are
/// refused whatever they say (ADR-0077). A notice names the tools whose
/// rules on one value the file still holds (ADR-0161).
pub(super) fn permission_gate(
    data: &DataDir,
    exe_dir: &Path,
    plugins: &PluginSources,
    bus: &EventBus,
    registry: &Arc<ToolRegistry>,
    language: Lang,
) -> anyhow::Result<PermissionGate> {
    let file = data.permissions_file();
    let (settings, value_rules) = load_permissions(&file)
        .with_context(|| format!("permissions: cannot read {}", file.display()))?
        .map_or_else(
            || {
                let defaults = PermissionSettings {
                    revision: 0,
                    rules: Vec::new(),
                    protected_folders: default_protected_folders(),
                    forbidden_folders: Vec::new(),
                };
                (defaults, ValueRules::default())
            },
            |stored| (stored.settings, stored.value_rules),
        );
    let installation = installation_folders(exe_dir, plugins);
    let installation: Vec<String> = installation
        .iter()
        .map(|folder| folder.to_string_lossy().into_owned())
        .collect();
    let installation: Vec<&str> = installation.iter().map(String::as_str).collect();
    let models = data.models_dir();
    let models = models.to_string_lossy();
    let gate = PermissionGate::new(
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
    })?;
    if let Some(notice) = texts::value_rules(language, &value_rules) {
        bus.notify(NoticeLevel::Warning, notice, Delivery::Shown);
    }
    Ok(gate)
}

mod texts {
    use std::collections::BTreeSet;

    use jarvis_protocol::Lang;
    use jarvis_storage::ValueRules;

    /// The notice on the rules on one value the file still holds, naming the
    /// tools alone; `None` when it holds none.
    pub(super) fn value_rules(lang: Lang, rules: &ValueRules) -> Option<String> {
        let ValueRules { blocked, ignored } = rules;
        if blocked.is_empty() && ignored.is_empty() {
            return None;
        }
        let (intro, blocked_title, ignored_title, fix) = match lang {
            Lang::Fr => (
                "Jarvis ne lit plus les règles sur une valeur.",
                "Outils bloqués : ",
                "Autorisations oubliées : ",
                "Réglez-les dans Fonctions ; un outil absent de cette page se corrige dans \
                 permissions.toml, Jarvis fermé.",
            ),
            Lang::En => (
                "Jarvis no longer reads rules on a value.",
                "Blocked tools: ",
                "Forgotten permissions: ",
                "Set them in Fonctions; a tool missing from that page is corrected in \
                 permissions.toml, with Jarvis closed.",
            ),
        };
        let sentence = |title: &str, tools: &BTreeSet<String>| {
            (!tools.is_empty()).then(|| {
                let names: Vec<&str> = tools.iter().map(String::as_str).collect();
                format!("{title}{}.", names.join(", "))
            })
        };
        let sentences = [
            Some(intro.to_owned()),
            sentence(blocked_title, blocked),
            sentence(ignored_title, ignored),
            Some(fix.to_owned()),
        ];
        let said: Vec<String> = sentences.into_iter().flatten().collect();
        Some(said.join(" "))
    }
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
    fn the_notice_names_the_tools_and_leaves_out_an_empty_list() {
        let tools = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
        assert_eq!(texts::value_rules(Lang::Fr, &ValueRules::default()), None);
        let both = ValueRules {
            blocked: tools(&["files.delete", "mail.send"]),
            ignored: tools(&["files.write"]),
        };
        assert_eq!(
            texts::value_rules(Lang::Fr, &both).as_deref(),
            Some(
                "Jarvis ne lit plus les règles sur une valeur. Outils bloqués : files.delete, \
                 mail.send. Autorisations oubliées : files.write. Réglez-les dans Fonctions ; un \
                 outil absent de cette page se corrige dans permissions.toml, Jarvis fermé."
            )
        );
        let blocked_only = ValueRules {
            ignored: tools(&[]),
            ..both
        };
        let said = texts::value_rules(Lang::En, &blocked_only).unwrap();
        assert!(
            said.contains("Blocked tools: files.delete, mail.send."),
            "{said}"
        );
        assert!(!said.contains("Forgotten"), "{said}");
    }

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
