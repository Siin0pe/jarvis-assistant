//! The labels of the core's own tools, which no manifest declares. A leaf:
//! the permission gate puts them on a step, and the orchestrator writes
//! them in an answer in place of the tools' names.

use jarvis_protocol::{CoreToolName, ToolLabel};

/// The label of one of the core's tools, which no manifest declares; a test
/// holds one for each of `CoreToolName::ALL`. A new tool does not
/// compile until it has its label.
pub(crate) fn core_label(tool: CoreToolName) -> ToolLabel {
    let (en, fr) = match tool {
        CoreToolName::UiShow => ("Show a view", "Afficher une vue"),
        CoreToolName::ListenPause => ("Pause", "Se mettre en pause"),
        CoreToolName::TurnStop => ("Stop talking", "Arrêter de parler"),
        CoreToolName::LoadSkill => ("Read a skill", "Lire une compétence"),
        CoreToolName::SettingsGet => ("Read the settings", "Lire les réglages"),
        CoreToolName::SettingsSet => ("Change a setting", "Changer un réglage"),
        CoreToolName::MemoryRemember => ("Remember a preference", "Retenir une préférence"),
        CoreToolName::PluginsList => ("List the plugins", "Lister les fonctions"),
        CoreToolName::PluginsEnable => ("Turn on a plugin", "Activer une fonction"),
        CoreToolName::ConnectionsAdd => ("Add a connection", "Ajouter une connexion"),
        CoreToolName::ConnectionsLink => ("Link an account", "Lier un compte"),
        CoreToolName::ToolsLoad => ("Load tools", "Charger des outils"),
    };
    ToolLabel {
        en: en.to_owned(),
        fr: fr.to_owned(),
    }
}
