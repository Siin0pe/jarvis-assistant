//! The policy of the core's own tools, which no manifest describes.

use jarvis_protocol::{CORE_PLUGIN, CoreToolName, Localized, ToolCall, ToolLabel, ToolPolicy};

/// A tool that only reads or shows, with nothing to confirm.
fn reads(tool: CoreToolName) -> ToolPolicy {
    ToolPolicy {
        name: tool.as_str().to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: true,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        label: Some(core_label(tool)),
    }
}

/// The label of one of the core's tools, which no manifest declares; a test
/// holds one for each of `CoreToolName::ALL` (JAR-238). A new tool does not
/// compile until it has its label.
fn core_label(tool: CoreToolName) -> ToolLabel {
    let (en, fr) = match tool {
        CoreToolName::UiShow => ("Show a view", "Afficher une vue"),
        CoreToolName::LoadSkill => ("Read a skill", "Lire une compétence"),
        CoreToolName::SettingsGet => ("Read the settings", "Lire les réglages"),
        CoreToolName::SettingsSet => ("Change a setting", "Changer un réglage"),
        CoreToolName::MemoryRemember => ("Remember a preference", "Retenir une préférence"),
        CoreToolName::PluginsEnable => ("Restart a plugin", "Rallumer une fonction"),
        CoreToolName::ListenPause => ("Pause listening", "Mettre l'écoute en pause"),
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
/// `settings.set` (JAR-192), `memory.remember` (JAR-177) and `plugins.enable`
/// (JAR-176), steps like any other. « Always » covers one setting only
/// (ADR-0010), and nothing for a preference: each one is the user's words.
/// A name that is no core tool has no policy, so its call never runs, as
/// for a plugin's tool no manifest describes (ADR-0053, JAR-199): the gate
/// knows nothing of it, and a permissive default would let it through.
pub(in crate::permissions) fn core_policy(tool: &str) -> Option<ToolPolicy> {
    let name = CoreToolName::from_name(tool)?;
    Some(match name {
        CoreToolName::MemoryRemember => ToolPolicy {
            read_only: false,
            summary: Some(summary("Remember \"{/text}\"", "Retenir « {/text} »")),
            always_allow_by: Some("/text".to_owned()),
            ..reads(name)
        },
        CoreToolName::PluginsEnable => ToolPolicy {
            read_only: false,
            summary: Some(summary(
                "Restart the plugin {/plugin}",
                "Rallumer la fonction {/plugin}",
            )),
            ..reads(name)
        },
        CoreToolName::SettingsSet => ToolPolicy {
            read_only: false,
            // No template: `settings_card` words each change (JAR-214).
            always_allow_by: Some("/key".to_owned()),
            ..reads(name)
        },
        // `listen.pause` only takes a capability away, as the direct command
        // « pause » does with no card (JAR-297): nothing to announce or
        // confirm, even after text from outside asked for it.
        CoreToolName::UiShow
        | CoreToolName::LoadSkill
        | CoreToolName::SettingsGet
        | CoreToolName::ListenPause => reads(name),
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
    fn reading_the_settings_and_loading_a_skill_are_reads() {
        for tool in [CoreToolName::SettingsGet, CoreToolName::LoadSkill] {
            let policy = core_policy(tool.as_str()).expect("a core tool");
            assert!(policy.read_only, "{tool:?}");
            assert_eq!(policy.confirm, None, "{tool:?}");
            assert_eq!(policy.always_allow_by, None, "{tool:?}");
        }
    }

    #[test]
    fn pausing_listening_asks_nothing_as_the_direct_command_does() {
        let pause = core_policy(CoreToolName::ListenPause.as_str()).expect("a core tool");
        assert!(pause.read_only, "no announcement, no card in any mode");
        assert_eq!(pause.confirm, None);
        assert_eq!(pause.always_allow_by, None);
        assert!(!pause.untrusted_output);
    }

    #[test]
    fn restarting_a_plugin_is_a_step_with_its_own_summary() {
        let enable = core_policy(CoreToolName::PluginsEnable.as_str()).expect("a core tool");
        assert!(!enable.read_only, "it starts a plugin again");
        assert_eq!(enable.always_allow_by, None);
        let summary = enable.summary.expect("a summary");
        assert_eq!(summary.en, "Restart the plugin {/plugin}");
        assert_eq!(summary.fr, "Rallumer la fonction {/plugin}");
    }

    #[test]
    fn a_name_that_is_no_core_tool_has_no_policy() {
        // Missing information refuses (JAR-199): no reading default.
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
