//! The policy of the core's own tools, which no manifest describes.

use jarvis_protocol::{CORE_PLUGIN, CoreToolName, Localized, ToolCall, ToolLabel, ToolPolicy};

/// A tool that only reads or shows, with nothing to confirm.
fn reads(tool: CoreToolName) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: tool.as_str().to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: true,
        changes_nothing: false,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        slow: None,
        label: Some(core_label(tool)),
    }
}

/// The label of one of the core's tools, which no manifest declares; a test
/// holds one for each of `CoreToolName::ALL`. A new tool does not
/// compile until it has its label.
fn core_label(tool: CoreToolName) -> ToolLabel {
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
        CoreToolName::ToolsLoad => ("Load tools", "Charger des outils"),
    };
    ToolLabel {
        en: en.to_owned(),
        fr: fr.to_owned(),
    }
}

/// A summary template, in English and in French.
fn summary(en: &str, fr: &str) -> Localized {
    Localized {
        en: en.to_owned(),
        fr: fr.to_owned(),
    }
}

/// The policy of the core's own tools: they only read or show, except
/// `settings.set`, `memory.remember`, `plugins.enable` and
/// `connections.add`, steps like any other. « Always » covers one setting only
/// (ADR-0010), and nothing for a preference: each one is the user's words.
/// A name that is no core tool has no policy, so its call never runs, as
/// for a plugin's tool no manifest describes (ADR-0053): the gate
/// knows nothing of it, and a permissive default would let it through.
pub(in crate::permissions) fn core_policy(tool: &str) -> Option<ToolPolicy> {
    let name = CoreToolName::from_name(tool)?;
    Some(match name {
        CoreToolName::MemoryRemember => ToolPolicy {
            read_only: false,
            summary: Some(summary("Remember \"{/text}\"", "Retenir « {/text} »")),
            ids: Vec::new(),
            always_allow_by: Some("/text".to_owned()),
            ..reads(name)
        },
        CoreToolName::PluginsEnable => ToolPolicy {
            read_only: false,
            summary: Some(summary(
                "Turn on the plugin {/plugin}",
                "Activer la fonction {/plugin}",
            )),
            ..reads(name)
        },
        CoreToolName::ConnectionsAdd => ToolPolicy {
            read_only: false,
            // `connections_card` words the card.
            summary: Some(summary(
                "Add the connection {/name}",
                "Ajouter la connexion {/name}",
            )),
            ..reads(name)
        },
        CoreToolName::SettingsSet => ToolPolicy {
            read_only: false,
            // No template: `settings_card` words each change.
            ids: Vec::new(),
            always_allow_by: Some("/key".to_owned()),
            ..reads(name)
        },
        // `listen.pause` and `turn.stop` only take a capability away, as
        // the direct commands « pause » and « stop » do with no card:
        // nothing to announce or confirm, even after text from outside
        // asked for it.
        CoreToolName::UiShow
        | CoreToolName::ListenPause
        | CoreToolName::TurnStop
        | CoreToolName::LoadSkill
        | CoreToolName::SettingsGet
        | CoreToolName::PluginsList
        | CoreToolName::ToolsLoad => reads(name),
    })
}

/// Whether `call` is one of the core's own tools.
pub(in crate::permissions) fn is_core(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_tool::MEMORY_REMEMBER;
    use crate::permissions::test_support::call;
    use crate::settings_tool::SETTINGS_SET;

    #[test]
    fn every_core_tool_has_a_label_in_both_languages() {
        for tool in CoreToolName::ALL {
            let tool = tool.as_str();
            let label = core_policy(tool).expect(tool).label.expect(tool);
            assert!(!label.en.is_empty() && !label.fr.is_empty(), "{tool}");
            assert_ne!(label.en, label.fr, "{tool}");
        }
    }

    #[test]
    fn a_core_tool_only_reads_except_changing_a_setting() {
        let show = core_policy("ui.show").expect("a core tool");
        assert!(show.read_only);
        assert_eq!(show.confirm, None);
        assert_eq!(show.summary, None);
        assert!(!show.untrusted_output);

        let set = core_policy(SETTINGS_SET).expect("a core tool");
        assert!(!set.read_only, "a change is a step like any other");
        assert_eq!(set.always_allow_by.as_deref(), Some("/key"));
        assert!(!set.untrusted_output);
    }

    #[test]
    fn reading_the_settings_and_loading_a_skill_or_tools_are_reads() {
        for tool in [
            CoreToolName::SettingsGet,
            CoreToolName::LoadSkill,
            CoreToolName::ToolsLoad,
        ] {
            let policy = core_policy(tool.as_str()).expect("a core tool");
            assert!(policy.read_only, "{tool:?}");
            assert_eq!(policy.confirm, None, "{tool:?}");
            assert_eq!(policy.always_allow_by, None, "{tool:?}");
        }
    }

    #[test]
    fn listing_the_plugins_is_a_read_with_nothing_to_confirm() {
        let list = core_policy(CoreToolName::PluginsList.as_str()).expect("a core tool");
        assert!(list.read_only, "it changes nothing");
        assert_eq!(list.confirm, None);
        assert_eq!(list.summary, None);
        assert_eq!(list.always_allow_by, None);
        assert!(!list.untrusted_output, "the manifests are the build's own");
    }

    #[test]
    fn pausing_and_stopping_ask_nothing_as_the_direct_commands_do() {
        for tool in [CoreToolName::ListenPause, CoreToolName::TurnStop] {
            let policy = core_policy(tool.as_str()).expect("a core tool");
            assert!(policy.read_only, "{tool:?}: no announcement, no card");
            assert_eq!(policy.confirm, None, "{tool:?}");
            assert_eq!(policy.always_allow_by, None, "{tool:?}");
            assert!(!policy.untrusted_output, "{tool:?}");
        }
    }

    #[test]
    fn turning_a_plugin_on_is_a_step_with_its_own_summary() {
        let enable = core_policy(CoreToolName::PluginsEnable.as_str()).expect("a core tool");
        assert!(!enable.read_only, "it starts a plugin");
        assert_eq!(enable.always_allow_by, None);
        let summary = enable.summary.expect("a summary");
        assert_eq!(summary.en, "Turn on the plugin {/plugin}");
        assert_eq!(summary.fr, "Activer la fonction {/plugin}");
    }

    #[test]
    fn adding_a_connection_is_a_step_with_no_always() {
        let add = core_policy(CoreToolName::ConnectionsAdd.as_str()).expect("a core tool");
        assert!(!add.read_only, "it adds a connection");
        assert_eq!(add.always_allow_by, None);
        assert!(!add.untrusted_output, "the core's own tool");
    }

    #[test]
    fn a_name_that_is_no_core_tool_has_no_policy() {
        // Missing information refuses: no reading default.
        assert_eq!(core_policy("web.fetch"), None);
        assert_eq!(core_policy(""), None);
    }

    #[test]
    fn only_the_core_plugin_is_the_cores() {
        assert!(is_core(&call(CORE_PLUGIN, "ui.show")));
        assert!(!is_core(&call("jarvis.mail", "ui.show")));
    }

    #[test]
    fn a_remembered_preference_is_a_step_with_no_always() {
        let remember = core_policy(MEMORY_REMEMBER).expect("a core tool");
        assert!(!remember.read_only, "it writes the memory");
        assert_eq!(remember.confirm, None);
        assert_eq!(remember.always_allow_by.as_deref(), Some("/text"));
        assert!(
            remember
                .summary
                .as_ref()
                .is_some_and(|summary| summary.both().iter().all(|text| text.contains("{/text}"))),
            "{remember:?}"
        );
        assert!(!remember.untrusted_output, "the core's own tool");
    }
}
