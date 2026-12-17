//! `plugin.list`'s scripted answer: the first built-in plugins of spec §6.4,
//! with tools, as the settings' « Fonctions » show them, and the full
//! screen's bar of functions.

use crate::command::CommandOutcome;
use crate::ids::PluginId;
use crate::plugin::{
    EngineSurface, FrontSurface, McpServerDecl, PLUGIN_API, PluginIcon, PluginInfo, PluginManifest,
    PluginMeta, PluginPermission, PluginState, PluginWindow, ToolPolicy,
};
use crate::tool::ToolLabel;
use crate::verdict::PermissionReason;

/// One tool of a plugin: its name, its French label, whether it only reads,
/// and why it asks for confirmation, if it does.
fn tool(name: &str, fr: &str, read_only: bool, confirm: Option<PermissionReason>) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        confirm,
        confirm_when: None,
        read_only,
        changes_nothing: false,
        shallow: false,
        summary: None,
        label: Some(ToolLabel {
            en: name.to_owned(),
            fr: fr.to_owned(),
        }),
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        slow: None,
    }
}

/// One built-in plugin of `plugin.list`, running, with one MCP server.
fn plugin(
    name: &str,
    title: &str,
    description: &str,
    permissions: Vec<PluginPermission>,
    hosts: &[&str],
    tools: Vec<ToolPolicy>,
) -> PluginInfo {
    PluginInfo {
        manifest: PluginManifest {
            plugin: PluginMeta {
                id: PluginId::new(format!("jarvis.{name}")),
                name: title.to_owned(),
                description: description.to_owned(),
                version: "0.1.0".to_owned(),
                api: PLUGIN_API.to_owned(),
                default_enabled: true,
                permissions,
                hosts: hosts.iter().map(|&h| h.to_owned()).collect(),
                requires: Vec::new(),
                icon: Some(match name {
                    "reminders" => PluginIcon::Bell,
                    "websearch" => PluginIcon::Search,
                    "files" => PluginIcon::Folder,
                    "mail_templates" => PluginIcon::Pen,
                    _ => PluginIcon::Document,
                }),
            },
            engine: Some(EngineSurface {
                mcp: vec![McpServerDecl {
                    name: name.to_owned(),
                    bin: format!("jarvis-{name}"),
                }],
                skills: Some("skills/".to_owned()),
                hooks: Vec::new(),
                tools,
            }),
            front: None,
            interface: None,
            settings: Vec::new(),
        },
        state: PluginState::Running,
    }
}

/// The files plugin, with its window of the last changes.
fn files() -> PluginInfo {
    use PermissionReason::{DeleteFile, SystemCommand};
    use PluginPermission::{Files, Screen, SystemCommands};
    let mut files = plugin(
        "files",
        "Fichiers et écran",
        "Lit et modifie tes fichiers, lance des commandes, regarde une zone de l'écran. Seules les suppressions et les commandes te demandent ton accord.",
        vec![Files, Screen, SystemCommands],
        &[],
        vec![
            ToolPolicy {
                changes_nothing: true,
                ..tool("files.search", "Chercher des fichiers", false, None)
            },
            tool("files.read", "Lire un fichier", true, None),
            tool("files.write", "Écrire un fichier", false, None),
            tool(
                "files.delete",
                "Supprimer un fichier",
                false,
                Some(DeleteFile),
            ),
            tool(
                "system.run",
                "Lancer une commande",
                false,
                Some(SystemCommand),
            ),
            tool(
                "files.recent",
                "Lister les derniers changements de fichiers",
                true,
                None,
            ),
        ],
    );
    files.manifest.front = Some(window());
    files
}

/// The page every window of the demo's plugins names.
fn window() -> FrontSurface {
    FrontSurface {
        widgets: Vec::new(),
        popups: Vec::new(),
        window: Some(PluginWindow {
            page: "window/index.html".to_owned(),
        }),
    }
}

/// The mail templates plugin, with its window.
fn mail_templates() -> PluginInfo {
    let mut templates = plugin(
        "mail_templates",
        "Modèles de mails",
        "Garde tes modèles de mails avec des champs à remplir, comme {prénom}, et les remplit pour un envoi par ta connexion Gmail ou Outlook.",
        Vec::new(),
        &[],
        vec![
            tool(
                "mail_templates.list",
                "Lister les modèles de mails",
                true,
                None,
            ),
            tool(
                "mail_templates.add",
                "Ajouter un modèle de mail",
                false,
                None,
            ),
            tool(
                "mail_templates.update",
                "Modifier un modèle de mail",
                false,
                None,
            ),
            tool(
                "mail_templates.remove",
                "Retirer un modèle de mail",
                false,
                None,
            ),
        ],
    );
    templates.manifest.front = Some(window());
    templates
}

/// The reminders plugin, with its window.
fn reminders() -> PluginInfo {
    let mut reminders = plugin(
        "reminders",
        "Rappels",
        "Crée, liste, modifie et reporte tes rappels, et les fait sonner à l'heure.",
        vec![PluginPermission::Notify],
        &[],
        vec![
            tool("reminders.list", "Lister les rappels", true, None),
            tool("reminders.create", "Créer un rappel", false, None),
            tool("reminders.update", "Modifier un rappel", false, None),
            tool(
                "reminders.done",
                "Marquer un rappel comme fait",
                false,
                None,
            ),
        ],
    );
    reminders.manifest.front = Some(window());
    reminders
}

/// `plugin.list`: the built-in plugins, all running.
#[must_use]
pub(super) fn plugin_list() -> CommandOutcome {
    use PermissionReason::EditDocument;
    use PluginPermission::{Network, Office};
    CommandOutcome::Plugins {
        plugins: vec![
            plugin(
                "websearch",
                "Recherche web",
                "Cherche sur le web et lit les pages utiles quand tu poses une question d'actualité.",
                vec![Network],
                &["api.search.brave.com"],
                vec![
                    tool("websearch.search", "Chercher sur le web", true, None),
                    tool("websearch.read", "Lire une page web", true, None),
                ],
            ),
            files(),
            plugin(
                "office",
                "Documents Office",
                "Rédige et retouche tes documents Word, PowerPoint et Excel en gardant leur mise en forme. Dans Word, tout passe en suivi des modifications.",
                vec![Office],
                &[],
                vec![
                    tool("docx.read", "Lire un Word", true, None),
                    tool("docx.edit", "Modifier un Word", false, Some(EditDocument)),
                ],
            ),
            reminders(),
            mail_templates(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use crate::command::CommandOutcome;

    /// The demo's plugins are manifests the core would load.
    #[test]
    fn listed_plugins_are_valid_manifests() {
        let CommandOutcome::Plugins { plugins } = super::plugin_list() else {
            panic!("plugin.list answers plugins");
        };
        assert_eq!(plugins.len(), 5);
        for plugin in plugins {
            plugin.manifest.validate().unwrap();
        }
    }
}
