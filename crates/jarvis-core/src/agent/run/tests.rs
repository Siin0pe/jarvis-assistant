use jarvis_protocol::{CORE_PLUGIN, PluginId, ToolSpec};
use serde_json::json;

use super::super::ports::RegisteredTool;
use super::super::skills::LOAD_SKILL;
use super::tools::{CoreTool, fit_tools, tool_specs};
use crate::quiet_tool;
use crate::ui_show::UI_SHOW;

fn tool(name: &str, plugin: &str) -> RegisteredTool {
    RegisteredTool {
        plugin_id: PluginId::new(plugin),
        spec: ToolSpec {
            name: name.to_owned(),
            description: String::new(),
            input_schema: json!({ "type": "object" }),
        },
    }
}

fn names(specs: &[ToolSpec]) -> Vec<&str> {
    specs.iter().map(|spec| spec.name.as_str()).collect()
}

#[test]
fn ui_show_pause_and_stop_are_always_offered_and_belong_to_the_core() {
    let (owners, specs) = tool_specs(Vec::new(), &[]);
    let always = [UI_SHOW, quiet_tool::LISTEN_PAUSE, quiet_tool::TURN_STOP];
    assert_eq!(names(&specs), always);
    for name in always {
        assert_eq!(
            owners.get(name),
            Some(&PluginId::new(CORE_PLUGIN)),
            "{name}"
        );
    }
}

#[test]
fn the_settings_tools_are_offered_only_when_something_answers_them() {
    let (_, specs) = tool_specs(Vec::new(), &[CoreTool::Settings]);
    let offered = names(&specs);
    for name in ["settings.get", "settings.set"] {
        assert!(offered.contains(&name), "{offered:?}");
    }
    let (_, without) = tool_specs(Vec::new(), &[]);
    assert!(!names(&without).contains(&"settings.get"), "{without:?}");
}

#[test]
fn the_memory_tool_is_offered_only_when_something_answers_it() {
    let (owners, specs) = tool_specs(Vec::new(), &[CoreTool::Memory]);
    assert!(names(&specs).contains(&crate::memory_tool::MEMORY_REMEMBER));
    assert_eq!(
        owners.get(crate::memory_tool::MEMORY_REMEMBER),
        Some(&PluginId::new(CORE_PLUGIN))
    );
    let (_, without) = tool_specs(Vec::new(), &[]);
    assert!(
        !names(&without).contains(&crate::memory_tool::MEMORY_REMEMBER),
        "{without:?}"
    );
}

#[test]
fn the_plugins_tools_are_offered_only_when_there_is_a_plugin() {
    let (owners, specs) = tool_specs(Vec::new(), &[CoreTool::Plugins]);
    let (_, without) = tool_specs(Vec::new(), &[]);
    for tool in [
        crate::plugins_tool::PLUGINS_LIST,
        crate::plugins_tool::PLUGINS_ENABLE,
    ] {
        assert!(names(&specs).contains(&tool), "{tool}");
        assert_eq!(owners.get(tool), Some(&PluginId::new(CORE_PLUGIN)));
        assert!(!names(&without).contains(&tool), "{tool}");
    }
}

#[test]
fn the_connections_tool_is_offered_only_when_the_host_answers_it() {
    let tool = crate::connections_tool::CONNECTIONS_ADD;
    let (owners, specs) = tool_specs(Vec::new(), &[CoreTool::Connections]);
    assert!(names(&specs).contains(&tool));
    assert_eq!(owners.get(tool), Some(&PluginId::new(CORE_PLUGIN)));
    let (_, without) = tool_specs(Vec::new(), &[]);
    assert!(!names(&without).contains(&tool), "{without:?}");
}

#[test]
fn load_skill_is_offered_only_when_there_are_skills() {
    let (owners, specs) = tool_specs(Vec::new(), &[CoreTool::Skills]);
    assert!(names(&specs).contains(&LOAD_SKILL));
    assert_eq!(owners.get(LOAD_SKILL), Some(&PluginId::new(CORE_PLUGIN)));
    let (_, without) = tool_specs(Vec::new(), &[]);
    assert!(!names(&without).contains(&LOAD_SKILL));
}

#[test]
fn a_plugin_tool_keeps_its_owner() {
    let (owners, specs) = tool_specs(vec![tool("files.read", "jarvis.files")], &[]);
    assert_eq!(
        owners.get("files.read"),
        Some(&PluginId::new("jarvis.files"))
    );
    assert!(names(&specs).contains(&"files.read"));
}

#[test]
fn a_plugin_tool_cannot_take_a_core_name_or_repeat_another() {
    let registered = vec![
        tool(UI_SHOW, "jarvis.files"),
        tool("files.read", "jarvis.files"),
        tool("files.read", "jarvis.other"),
    ];
    let (owners, specs) = tool_specs(registered, &[]);
    // `ui.show` is the core's alone: the plugin's is dropped, not doubled.
    assert_eq!(owners.get(UI_SHOW), Some(&PluginId::new(CORE_PLUGIN)));
    assert_eq!(
        names(&specs)
            .iter()
            .filter(|name| **name == UI_SHOW)
            .count(),
        1,
        "{specs:?}"
    );
    // The first plugin keeps `files.read`.
    assert_eq!(
        owners.get("files.read"),
        Some(&PluginId::new("jarvis.files"))
    );
    assert_eq!(
        names(&specs)
            .iter()
            .filter(|name| **name == "files.read")
            .count(),
        1
    );
}

/// A tool of `plugin` whose description takes about `tokens` tokens.
fn sized(name: &str, plugin: &str, tokens: usize) -> RegisteredTool {
    let mut tool = tool(name, plugin);
    tool.spec.description = "d".repeat(tokens * 3);
    tool
}

#[test]
fn a_connection_too_big_for_the_share_is_left_out_whole() {
    let mut registered = vec![sized("files.read", "jarvis.files", 100)];
    registered.extend((0..100).map(|n| sized(&format!("linear.t{n}"), "linear", 400)));
    let (mut owners, specs) = tool_specs(registered, &[]);
    let kept = fit_tools(&mut owners, specs, 12_000);
    let kept = names(&kept);
    assert_eq!(
        kept,
        [
            "files.read",
            UI_SHOW,
            quiet_tool::LISTEN_PAUSE,
            quiet_tool::TURN_STOP
        ]
    );
    assert!(owners.contains_key("files.read"));
    assert!(!owners.contains_key("linear.t0"), "{owners:?}");
}

#[test]
fn the_smallest_owners_are_kept_first_and_nothing_is_cut_when_all_fit() {
    let registered = vec![
        sized("big.a", "big", 600),
        sized("small.a", "small", 200),
        sized("mid.a", "mid", 400),
    ];
    let (mut owners, specs) = tool_specs(registered.clone(), &[]);
    let core: usize = specs[3..]
        .iter()
        .map(super::super::prompt::tool_tokens)
        .sum();
    let kept = fit_tools(&mut owners, specs, core + 650);
    assert_eq!(&names(&kept)[..2], ["small.a", "mid.a"]);
    assert!(!owners.contains_key("big.a"));

    let (mut owners, specs) = tool_specs(registered, &[]);
    let all = specs.clone();
    assert_eq!(fit_tools(&mut owners, specs, usize::MAX), all);
}
