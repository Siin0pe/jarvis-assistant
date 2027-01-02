//! The permission gate, read from `permissions.toml` or, before it exists,
//! from the spec's defaults (ADR-0239), guarding Jarvis's data and
//! installation folders (ADR-0240).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context as _;
use jarvis_core::{Delivery, EventBus, ObjectReader, OwnFolders, PermissionGate, ToolRegistry};
use jarvis_protocol::{Catalogues, KnownServices, Lang, NoticeLevel, PermissionSettings};
use jarvis_storage::{ConfigPermissions, DataDir, ValueRules, load_permissions};

use crate::builtin_plugins::PluginSources;
use crate::system_paths::{SystemPaths, default_protected_folders, startup_places};

/// The permission gate, on `permissions.toml` or, before it exists, the
/// spec's defaults: each tool at its default permission, this system's
/// protected folders (ADR-0239). The data folder and the
/// installation's folders, `exe_dir` the folder of Jarvis's executable, are
/// refused whatever they say (ADR-0240). A notice names the tools whose
/// rules on one value the file still holds (ADR-0239).
pub(super) fn permission_gate(
    data: &DataDir,
    installation: &[PathBuf],
    bus: &EventBus,
    registry: &Arc<ToolRegistry>,
    catalogues: &Catalogues,
    language: Lang,
    known: Arc<KnownServices>,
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
                    folder_deletion: false,
                };
                (defaults, ValueRules::default())
            },
            |stored| (stored.settings, stored.value_rules),
        );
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
        known,
    )
    .map(|gate| {
        gate.with_objects(Arc::clone(registry) as Arc<dyn ObjectReader>)
            .with_startup(&startup_places())
    })
    .with_context(|| {
        format!(
            "permissions: {} cannot be used (a folder that cannot be resolved, or a rule \
             that is refused)",
            file.display()
        )
    })?;
    match texts::value_rules(catalogues, language, &value_rules) {
        Ok(Some(notice)) => bus.notify(NoticeLevel::Warning, notice, Delivery::Shown),
        Ok(None) => {}
        Err(err) => {
            tracing::error!(error = %err, "the value rules notice cannot be written");
        }
    }
    Ok(gate)
}

mod texts {
    use std::collections::BTreeSet;

    use jarvis_protocol::{CatalogueError, Catalogues, Lang, MessageArgs};
    use jarvis_storage::ValueRules;

    /// The notice on the rules on one value the file still holds, naming the
    /// tools alone; `None` when it holds none.
    ///
    /// # Errors
    ///
    /// [`CatalogueError`] when a message is missing or cannot be formatted.
    pub(super) fn value_rules(
        catalogues: &Catalogues,
        lang: Lang,
        rules: &ValueRules,
    ) -> Result<Option<String>, CatalogueError> {
        let ValueRules { blocked, ignored } = rules;
        if blocked.is_empty() && ignored.is_empty() {
            return Ok(None);
        }
        let mut said =
            vec![catalogues.format(lang, "permission-value-rules-intro", &MessageArgs::new())?];
        let sentence =
            |id: &str, tools: &BTreeSet<String>| -> Result<Option<String>, CatalogueError> {
                if tools.is_empty() {
                    return Ok(None);
                }
                let names: Vec<&str> = tools.iter().map(String::as_str).collect();
                let names = names.join(", ");
                let args = MessageArgs::new().text("tools", &names);
                catalogues.format(lang, id, &args).map(Some)
            };
        if let Some(sentence) = sentence("permission-value-rules-blocked", blocked)? {
            said.push(sentence);
        }
        if let Some(sentence) = sentence("permission-value-rules-ignored", ignored)? {
            said.push(sentence);
        }
        said.push(catalogues.format(lang, "permission-value-rules-fix", &MessageArgs::new())?);
        Ok(Some(said.join(" ")))
    }
}

/// The installation's folders (ADR-0240): the folder of Jarvis's executable,
/// where its programs and the plugins' servers are, the plugins' programs
/// folder when it is another one, and the folder of the plugins' manifests,
/// read at the next start. On Windows the resources are beside the
/// executable; in the Linux `AppImage` they are under `usr/lib`, so the
/// manifests' folder is named on its own.
pub(super) fn installation_folders(exe_dir: &Path, plugins: &PluginSources) -> Vec<PathBuf> {
    // A copy: the list is owned.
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
    use jarvis_protocol::PermissionReason;

    use super::{
        DataDir, EventBus, Lang, Path, PluginSources, ToolRegistry, ValueRules,
        installation_folders, permission_gate, texts,
    };
    use crate::system_paths::parent_tests::Machine;

    /// A `permissions.toml` written before the startup places existed, its
    /// protected folders emptied by the user: they are guarded all the same.
    #[tokio::test]
    async fn an_older_permissions_file_still_guards_what_runs_at_startup() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().to_path_buf();
        let data = DataDir::new(&dir);
        data.create().unwrap();
        std::fs::write(
            data.permissions_file(),
            "revision = 3\nrules = []\nprotectedFolders = []\n",
        )
        .unwrap();
        let bus = EventBus::new();
        let gate = permission_gate(
            &data,
            &[],
            &bus,
            &Arc::new(ToolRegistry::new(Arc::new(StdioLauncher))),
            &crate::i18n::catalogues().unwrap(),
            Lang::Fr,
            Arc::new(jarvis_plugins::known_services()),
        )
        .unwrap();
        let profile = jarvis_desktop::startup_places()
            .into_iter()
            .find(|place| place.ends_with(".bashrc"))
            .unwrap();
        let machine = Machine::of(temp, dir, bus, gate);
        let (card, _) = machine.review("files.delete", &profile).await;
        assert_eq!(
            card.unwrap().calls[0].reason,
            Some(PermissionReason::ProtectedFolder)
        );
    }

    #[test]
    fn the_notice_names_the_tools_and_leaves_out_an_empty_list() {
        let catalogues = crate::i18n::catalogues().unwrap();
        let tools = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
        assert_eq!(
            texts::value_rules(&catalogues, Lang::Fr, &ValueRules::default()).unwrap(),
            None
        );
        let both = ValueRules {
            blocked: tools(&["files.delete", "mail.send"]),
            ignored: tools(&["files.write"]),
        };
        assert_eq!(
            texts::value_rules(&catalogues, Lang::Fr, &both)
                .unwrap()
                .as_deref(),
            Some(
                "Je ne lis plus les règles sur une valeur. Outils bloqués : files.delete, \
                 mail.send. Autorisations oubliées : files.write. Règle-les dans Fonctions ; un \
                 outil absent de cette page se corrige dans permissions.toml, Jarvis fermé."
            )
        );
        assert_eq!(
            texts::value_rules(&catalogues, Lang::En, &both)
                .unwrap()
                .as_deref(),
            Some(
                "I no longer read rules on a value. Blocked tools: files.delete, mail.send. \
                 Forgotten permissions: files.write. Set them in Fonctions; a tool missing from \
                 that page is corrected in permissions.toml, with Jarvis closed."
            )
        );
        let blocked_only = ValueRules {
            ignored: tools(&[]),
            ..both
        };
        let said = texts::value_rules(&catalogues, Lang::En, &blocked_only)
            .unwrap()
            .unwrap();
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
