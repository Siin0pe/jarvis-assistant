//! `plugin.list`'s scripted answer: the first built-in plugins of spec §6.4,
//! with tools, as the settings' « Fonctions » show them, and the full
//! screen's bar of functions.

use crate::command::CommandOutcome;
use crate::ids::PluginId;
use crate::plugin::{
    EngineSurface, FrontSurface, HomeCredit, HomeSurface, McpServerDecl, PLUGIN_API, PluginIcon,
    PluginInfo, PluginManifest, PluginMeta, PluginPermission, PluginState, PluginWindow,
    ToolAccess, ToolPolicy,
};
use crate::tool::{Localized, ToolLabel};
use crate::verdict::PermissionReason;

/// One tool of a plugin: its name, its French label, what it does to the
/// data, and why it asks for confirmation, if it does.
fn tool(name: &str, fr: &str, access: ToolAccess, confirm: Option<PermissionReason>) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        confirm,
        confirm_when: None,
        access,
        summary: None,
        label: Some(ToolLabel::en_fr(name, fr)),
        paths: Vec::new(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        card: Vec::new(),
    }
}

/// A tool that offers a request on the full screen at rest.
fn suggested(mut tool: ToolPolicy, en: &str, fr: &str) -> ToolPolicy {
    tool.suggestion = Some(Localized::en_fr(en, fr));
    tool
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
                name: Localized::new(title),
                description: Localized::new(description),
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
                tools,
            }),
            front: None,
            home: None,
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
        "Reads and edits your files, runs commands, looks at a region of the screen. Only deletions and commands ask for your agreement.",
        vec![Files, Screen, SystemCommands],
        &[],
        vec![
            tool(
                "files.search",
                "Chercher des fichiers",
                ToolAccess::ChangesNothing,
                None,
            ),
            tool("files.read", "Lire un fichier", ToolAccess::Reads, None),
            tool(
                "files.write",
                "Écrire un fichier",
                ToolAccess::Changes,
                None,
            ),
            tool(
                "files.delete",
                "Supprimer un fichier",
                ToolAccess::Changes,
                Some(DeleteFile),
            ),
            tool(
                "system.run",
                "Lancer une commande",
                ToolAccess::Changes,
                Some(SystemCommand),
            ),
            tool(
                "files.recent",
                "Lister les derniers changements de fichiers",
                ToolAccess::Reads,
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
        "Keeps your mail templates with fields to fill in, such as {first name}, and fills them for sending with your Gmail or Outlook connection.",
        Vec::new(),
        &[],
        vec![
            tool(
                "mail_templates.list",
                "Lister les modèles de mails",
                ToolAccess::Reads,
                None,
            ),
            tool(
                "mail_templates.add",
                "Ajouter un modèle de mail",
                ToolAccess::Changes,
                None,
            ),
            tool(
                "mail_templates.update",
                "Modifier un modèle de mail",
                ToolAccess::Changes,
                None,
            ),
            tool(
                "mail_templates.remove",
                "Retirer un modèle de mail",
                ToolAccess::Changes,
                None,
            ),
        ],
    );
    templates.manifest.front = Some(window());
    templates
}

/// The notes plugin, with its window.
fn notes() -> PluginInfo {
    let mut notes = plugin(
        "notes",
        "Mes notes",
        "Keeps your notes on this computer, and finds, changes and deletes them when you ask.",
        Vec::new(),
        &[],
        vec![
            tool("notes.add", "Prendre une note", ToolAccess::Changes, None),
            suggested(
                tool(
                    "notes.list",
                    "Lister ou chercher les notes",
                    ToolAccess::Reads,
                    None,
                ),
                "List my notes",
                "Quelles sont mes notes ?",
            ),
            tool("notes.read", "Lire une note", ToolAccess::Reads, None),
            tool(
                "notes.update",
                "Modifier une note",
                ToolAccess::Changes,
                None,
            ),
            tool(
                "notes.remove",
                "Effacer une note",
                ToolAccess::Changes,
                Some(PermissionReason::DeleteData),
            ),
        ],
    );
    notes.manifest.front = Some(window());
    notes
}

/// The reminders plugin, with its window.
fn reminders() -> PluginInfo {
    let mut reminders = plugin(
        "reminders",
        "Rappels",
        "Creates, lists, changes and postpones your reminders, and rings them on time.",
        vec![PluginPermission::Notify],
        &[],
        vec![
            suggested(
                tool(
                    "reminders.list",
                    "Lister les rappels",
                    ToolAccess::Reads,
                    None,
                ),
                "What are my reminders?",
                "Quels sont mes rappels ?",
            ),
            tool(
                "reminders.create",
                "Créer un rappel",
                ToolAccess::Changes,
                None,
            ),
            tool(
                "reminders.update",
                "Modifier un rappel",
                ToolAccess::Changes,
                None,
            ),
            tool(
                "reminders.done",
                "Marquer un rappel comme fait",
                ToolAccess::Changes,
                None,
            ),
        ],
    );
    reminders.manifest.front = Some(window());
    reminders.manifest.home = Some(HomeSurface {
        line: true,
        credit: None,
    });
    reminders
}

/// The weather plugin, with its line under the clock and its credit link.
fn weather() -> PluginInfo {
    use PluginPermission::{Network, Notify};
    let mut weather = plugin(
        "weather",
        "Météo",
        "Reads the weather of the city you typed from Open-Meteo and pushes its line under the clock.",
        vec![Network, Notify],
        &["geocoding-api.open-meteo.com", "api.open-meteo.com"],
        Vec::new(),
    );
    weather.manifest.plugin.default_enabled = false;
    weather.manifest.home = Some(HomeSurface {
        line: true,
        credit: Some(HomeCredit {
            text: Localized::en_fr(
                "Data: Open-Meteo.com (CC BY 4.0)",
                "Données : Open-Meteo.com (CC BY 4.0)",
            ),
            url: "https://open-meteo.com/".to_owned(),
        }),
    });
    weather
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
                "Searches the web and reads useful pages when you ask a question about current events.",
                vec![Network],
                &["api.search.brave.com"],
                vec![
                    suggested(
                        tool(
                            "websearch.search",
                            "Chercher sur le web",
                            ToolAccess::Reads,
                            None,
                        ),
                        "Search the latest news",
                        "Cherche les dernières nouvelles",
                    ),
                    tool(
                        "websearch.read",
                        "Lire une page web",
                        ToolAccess::Reads,
                        None,
                    ),
                ],
            ),
            files(),
            plugin(
                "office",
                "Documents Office",
                "Writes and edits your Word, PowerPoint and Excel documents while keeping their formatting. In Word, everything goes into tracked changes.",
                vec![Office],
                &[],
                vec![
                    tool("docx.read", "Lire un Word", ToolAccess::Reads, None),
                    tool(
                        "docx.edit",
                        "Modifier un Word",
                        ToolAccess::Changes,
                        Some(EditDocument),
                    ),
                ],
            ),
            weather(),
            reminders(),
            mail_templates(),
            notes(),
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
        assert_eq!(plugins.len(), 7);
        for plugin in plugins {
            plugin.manifest.validate().unwrap();
        }
    }
}
