//! `plugin.list`'s scripted answer: the first built-in plugins of spec §6.4,
//! as the settings' « Fonctions » mockup shows them (JAR-154), and the full
//! screen's function chips (JAR-145).

use crate::command::CommandOutcome;
use crate::ids::PluginId;
use crate::plugin::{
    EngineSurface, FrontSurface, McpServerDecl, PLUGIN_API, PluginInfo, PluginManifest, PluginMeta,
    PluginPermission, PluginState, Widget, WidgetSlot,
};

/// One built-in plugin of `plugin.list`, running, with one MCP server and
/// one widget.
fn plugin(
    name: &str,
    title: &str,
    description: &str,
    permissions: Vec<PluginPermission>,
    hosts: &[&str],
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
            },
            engine: Some(EngineSurface {
                mcp: vec![McpServerDecl {
                    name: name.to_owned(),
                    bin: format!("jarvis-{name}"),
                }],
                skills: Some("skills/".to_owned()),
                hooks: Vec::new(),
                tools: Vec::new(),
            }),
            front: Some(FrontSurface {
                widgets: vec![Widget {
                    id: "popup".to_owned(),
                    entry: "widget.js".to_owned(),
                    slot: WidgetSlot::PanelLeft,
                    events: Vec::new(),
                    commands: Vec::new(),
                }],
                popups: Vec::new(),
            }),
            interface: None,
            settings: Vec::new(),
        },
        state: PluginState::Running,
    }
}

/// `plugin.list`: the built-in plugins, all running.
#[must_use]
pub(super) fn plugin_list() -> CommandOutcome {
    use PluginPermission::{Files, Mail, Network, Office, Screen, SystemCommands};
    CommandOutcome::Plugins {
        plugins: vec![
            plugin(
                "websearch",
                "Recherche web",
                "Cherche sur le web et lit les pages utiles quand tu poses une question d'actualité.",
                vec![Network],
                &["api.search.brave.com"],
            ),
            plugin(
                "files",
                "Fichiers et écran",
                "Lit et modifie tes fichiers, lance des commandes, regarde une zone de l'écran. Seules les suppressions et les commandes te demandent ton accord.",
                vec![Files, Screen, SystemCommands],
                &[],
            ),
            plugin(
                "office",
                "Documents Office",
                "Rédige et retouche tes documents Word, PowerPoint et Excel en gardant leur mise en forme. Dans Word, tout passe en suivi des modifications.",
                vec![Office],
                &[],
            ),
            plugin(
                "mailtemplates",
                "Modèles d'e-mails",
                "Prépare un e-mail à partir de tes modèles et l'ouvre dans ta messagerie. N'envoie jamais rien seul.",
                vec![Files, Mail],
                &[],
            ),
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
        assert_eq!(plugins.len(), 4);
        for plugin in plugins {
            plugin.manifest.validate().unwrap();
        }
    }
}
