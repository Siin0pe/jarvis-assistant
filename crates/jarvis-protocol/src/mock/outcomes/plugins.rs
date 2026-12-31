//! `plugin.list`'s scripted answer: the first built-in plugins of spec §6.4,
//! with tools, as the settings' « Fonctions » show them, and the full
//! screen's bar of functions.

use crate::command::CommandOutcome;
use crate::ids::PluginId;
use crate::plugin::{
    EngineSurface, FrontSurface, HomeCredit, HomeSurface, McpServerDecl, PLUGIN_API, PluginInfo,
    PluginManifest, PluginMeta, PluginPermission, PluginState, PluginWindow, ToolAsk, ToolEffect,
    ToolPolicy,
};
use crate::tool::{Localized, ToolLabel};

const READ: ToolEffect = ToolEffect {
    changes: false,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const CHANGE: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const DELETE: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: false,
    ask: ToolAsk::Default,
};

const ASK_LOCAL: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Default,
};

const ASK_LEAVES: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: true,
    ask: ToolAsk::Default,
};

/// One tool of a plugin: its name, its French label and its neutral effect.
fn tool(name: &str, fr: &str, effect: ToolEffect) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        effect,
        confirm_when: None,
        shallow: false,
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
                icon: Some("icon.svg".to_owned()),
            },
            engine: Some(EngineSurface {
                prepare_cards: false,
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
            accounts: Vec::new(),
        },
        state: PluginState::Running,
        icon_svg: Some(icon(name)),
    }
}

/// The demo's drawing for the plugin `name`, as its `icon.svg` would hold it.
fn icon(name: &str) -> String {
    let path = match name {
        "reminders" => "M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9M13.73 21a2 2 0 0 1-3.46 0",
        "websearch" => "M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0zM20 20l-4-4",
        "files" => "M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z",
        "mail_templates" => "M12 20h9M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z",
        _ => "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6",
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
         stroke=\"#000\" stroke-width=\"1.5\"><path d=\"{path}\"/></svg>"
    )
}

/// The files plugin, with its window of the last changes.
fn files() -> PluginInfo {
    use PluginPermission::{Files, Screen, SystemCommands};
    let mut files = plugin(
        "files",
        "Fichiers et écran",
        "Reads and edits your files, runs commands, looks at a region of the screen. Only deletions and commands ask for your agreement.",
        vec![Files, Screen, SystemCommands],
        &[],
        vec![
            tool("files.search", "Chercher des fichiers", READ),
            tool("files.read", "Lire un fichier", READ),
            tool("files.write", "Écrire un fichier", CHANGE),
            tool("files.delete", "Supprimer un fichier", DELETE),
            tool("system.run", "Lancer une commande", ASK_LEAVES),
            tool(
                "files.recent",
                "Lister les derniers changements de fichiers",
                READ,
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
            tool("mail_templates.list", "Lister les modèles de mails", READ),
            tool("mail_templates.add", "Ajouter un modèle de mail", CHANGE),
            tool(
                "mail_templates.update",
                "Modifier un modèle de mail",
                CHANGE,
            ),
            tool("mail_templates.remove", "Retirer un modèle de mail", DELETE),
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
            tool("notes.add", "Prendre une note", CHANGE),
            suggested(
                tool("notes.list", "Lister ou chercher les notes", READ),
                "List my notes",
                "Quelles sont mes notes ?",
            ),
            tool("notes.read", "Lire une note", READ),
            tool("notes.update", "Modifier une note", CHANGE),
            tool("notes.remove", "Effacer une note", DELETE),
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
                tool("reminders.list", "Lister les rappels", READ),
                "What are my reminders?",
                "Quels sont mes rappels ?",
            ),
            tool("reminders.create", "Créer un rappel", CHANGE),
            tool("reminders.update", "Modifier un rappel", CHANGE),
            tool("reminders.done", "Marquer un rappel comme fait", CHANGE),
        ],
    );
    reminders.manifest.front = Some(window());
    reminders.manifest.home = Some(HomeSurface {
        line: true,
        read: None,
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
        read: None,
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
    use PluginPermission::{Files, Network};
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
                        tool("websearch.search", "Chercher sur le web", READ),
                        "Search the latest news",
                        "Cherche les dernières nouvelles",
                    ),
                    tool("websearch.read", "Lire une page web", READ),
                ],
            ),
            files(),
            plugin(
                "office",
                "Documents Office",
                "Writes and edits your Word, PowerPoint and Excel documents while keeping their formatting. In Word, everything goes into tracked changes.",
                vec![Files],
                &[],
                vec![
                    tool("docx.read", "Lire un Word", READ),
                    tool("docx.edit", "Modifier un Word", ASK_LOCAL),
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
