//! The policy of the core's own tools, which no manifest describes.

use jarvis_protocol::{
    CORE_PLUGIN, CoreToolName, Lang, Localized, PathLookup, ToolAsk, ToolCall, ToolEffect,
    ToolRules,
};

use crate::core_label::core_label;
use crate::messages;

/// A read, local, that asks nothing by default.
const READ: ToolEffect = ToolEffect {
    changes: false,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

/// A local change that asks nothing by default.
const CHANGE: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

/// A tool that only reads or shows, with nothing to confirm.
fn reads(tool: CoreToolName) -> ToolRules {
    ToolRules {
        ids: Vec::new(),
        effect: READ,
        shallow: false,
        slow: None,
        receipt: None,
        confirm_when: None,
        summary: None,
        paths: Vec::new(),
        path_lookup: PathLookup::Exact,
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
        opens: None,
        label: Some(core_label(tool)),
        card: Vec::new(),
    }
}

/// A summary or a receipt template, in English and in French.
fn template(words: fn(Lang, &str) -> String, pointer: &str) -> Localized {
    messages::localized(|lang| words(lang, pointer))
}

/// The policy of the core's own tools: they only read or show, except
/// `settings.set`, `memory.remember`, `plugins.enable`, `connections.add`
/// and `connections.link`, steps like any other; `connections.find` reads
/// the registry and gives text from outside. « Always » covers one
/// setting only (ADR-0010), and nothing for a preference: each one is the
/// user's words.
/// A name that is no core tool has no policy, so its call never runs, as
/// for a plugin's tool no manifest describes (ADR-0053): the gate
/// knows nothing of it, and a permissive default would let it through.
pub(in crate::permissions) fn core_policy(tool: &str) -> Option<ToolRules> {
    let name = CoreToolName::from_name(tool)?;
    Some(match name {
        CoreToolName::MemoryRemember => ToolRules {
            effect: CHANGE,
            receipt: Some(template(messages::remembered_receipt, "{/text}")),
            summary: Some(template(messages::remember_step, "{/text}")),
            ids: Vec::new(),
            always_allow_by: Some("/text".to_owned()),
            ..reads(name)
        },
        // The receipt names the plugin by its manifest's name, as the loop
        // found it: the model may give its identifier.
        CoreToolName::PluginsEnable => ToolRules {
            effect: CHANGE,
            receipt: Some(messages::localized(messages::plugin_turned_on)),
            summary: Some(template(messages::turn_on_plugin, "{/plugin}")),
            ..reads(name)
        },
        CoreToolName::ConnectionsFind => ToolRules {
            effect: ToolEffect {
                leaves: true,
                ..READ
            },
            untrusted_output: true,
            ..reads(name)
        },
        CoreToolName::ConnectionsAdd => ToolRules {
            effect: ToolEffect {
                leaves: true,
                ..CHANGE
            },
            // `connections_card` words the card, and `connections_tool`
            // the receipt, from the address.
            summary: Some(messages::localized(messages::tool_connections_add)),
            ..reads(name)
        },
        CoreToolName::ConnectionsLink => ToolRules {
            effect: ToolEffect {
                leaves: true,
                ..CHANGE
            },
            // `connections_card` words the card, and `account_tool` the
            // receipt, from the account.
            summary: Some(messages::localized(messages::tool_connections_link)),
            ..reads(name)
        },
        CoreToolName::SettingsSet => ToolRules {
            effect: CHANGE,
            // No template: `settings_card` words each change, and
            // `settings_tool::changed` its receipt.
            ids: Vec::new(),
            always_allow_by: Some("/key".to_owned()),
            ..reads(name)
        },
        // `listen.pause` and `turn.stop` only take a capability away, as
        // the short intent request's pause and « stop » do with no card:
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
    use jarvis_protocol::{Lang, ToolAsk};

    #[test]
    fn every_core_tool_has_a_label_in_both_languages() {
        for tool in CoreToolName::ALL {
            let tool = tool.as_str();
            let label = core_policy(tool).expect(tool).label.expect(tool);
            assert!(
                !label.get(Lang::En).is_empty() && !label.get(Lang::Fr).is_empty(),
                "{tool}"
            );
            assert_ne!(label.get(Lang::En), label.get(Lang::Fr), "{tool}");
        }
    }

    #[test]
    fn a_core_tool_only_reads_except_changing_a_setting() {
        let show = core_policy("ui.show").expect("a core tool");
        assert!(show.reads_only());
        assert_eq!(show.effect.ask, ToolAsk::Never);
        assert_eq!(show.summary, None);
        assert!(!show.untrusted_output);

        let set = core_policy(SETTINGS_SET).expect("a core tool");
        assert!(!set.reads_only(), "a change is a step like any other");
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
            assert!(policy.reads_only(), "{tool:?}");
            assert_eq!(policy.effect.ask, ToolAsk::Never, "{tool:?}");
            assert_eq!(policy.always_allow_by, None, "{tool:?}");
        }
    }

    #[test]
    fn listing_the_plugins_is_a_read_with_nothing_to_confirm() {
        let list = core_policy(CoreToolName::PluginsList.as_str()).expect("a core tool");
        assert!(list.reads_only(), "it changes nothing");
        assert_eq!(list.effect.ask, ToolAsk::Never);
        assert_eq!(list.summary, None);
        assert_eq!(list.always_allow_by, None);
        assert!(!list.untrusted_output, "the manifests are the build's own");
    }

    #[test]
    fn pausing_and_stopping_ask_nothing_as_the_direct_commands_do() {
        for tool in [CoreToolName::ListenPause, CoreToolName::TurnStop] {
            let policy = core_policy(tool.as_str()).expect("a core tool");
            assert!(policy.reads_only(), "{tool:?}: no announcement, no card");
            assert_eq!(policy.effect.ask, ToolAsk::Never, "{tool:?}");
            assert_eq!(policy.always_allow_by, None, "{tool:?}");
            assert!(!policy.untrusted_output, "{tool:?}");
        }
    }

    #[test]
    fn turning_a_plugin_on_is_a_step_with_its_own_summary() {
        let enable = core_policy(CoreToolName::PluginsEnable.as_str()).expect("a core tool");
        assert!(!enable.reads_only(), "it starts a plugin");
        assert_eq!(enable.always_allow_by, None);
        let summary = enable.summary.expect("a summary");
        assert_eq!(summary.get(Lang::En), "Turn on the plugin {/plugin}");
        assert_eq!(summary.get(Lang::Fr), "Activer la fonction {/plugin}");
    }

    #[test]
    fn finding_a_server_reads_with_untrusted_output() {
        let find = core_policy(CoreToolName::ConnectionsFind.as_str()).expect("a core tool");
        assert!(find.reads_only(), "it records no connection");
        assert_eq!(find.always_allow_by, None);
        assert!(find.untrusted_output, "the registry picks the address");
    }

    #[test]
    fn adding_a_connection_is_a_step_with_no_always() {
        let add = core_policy(CoreToolName::ConnectionsAdd.as_str()).expect("a core tool");
        assert!(!add.reads_only(), "it adds a connection");
        assert_eq!(add.always_allow_by, None);
        assert!(!add.untrusted_output, "the core's own tool");
    }

    #[test]
    fn linking_an_account_is_a_step_with_no_always() {
        let link = core_policy(CoreToolName::ConnectionsLink.as_str()).expect("a core tool");
        assert!(!link.reads_only(), "it links an account");
        assert_eq!(link.always_allow_by, None);
        assert!(!link.untrusted_output, "the core's own tool");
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
        assert!(!remember.reads_only(), "it writes the memory");
        assert_eq!(remember.effect.ask, ToolAsk::Never);
        assert_eq!(remember.always_allow_by.as_deref(), Some("/text"));
        assert!(
            remember
                .summary
                .as_ref()
                .is_some_and(|summary| summary.values().all(|text| text.contains("{/text}"))),
            "{remember:?}"
        );
        assert!(!remember.untrusted_output, "the core's own tool");
    }
}
