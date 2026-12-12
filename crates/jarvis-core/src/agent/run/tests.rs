use jarvis_protocol::{PluginId, ToolSpec};
use serde_json::json;

use super::super::ports::RegisteredTool;
use super::tools::{CoreTool, tool_specs};
use super::*;
use crate::listen_tool::LISTEN_PAUSE;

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
fn ui_show_and_listen_pause_are_always_offered_and_belong_to_the_core() {
    let (owners, specs) = tool_specs(Vec::new(), &[]);
    assert_eq!(names(&specs), [UI_SHOW, LISTEN_PAUSE]);
    for name in [UI_SHOW, LISTEN_PAUSE] {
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
fn the_plugins_tool_is_offered_only_when_there_is_a_plugin() {
    let (owners, specs) = tool_specs(Vec::new(), &[CoreTool::Plugins]);
    assert!(names(&specs).contains(&crate::plugins_tool::PLUGINS_ENABLE));
    assert_eq!(
        owners.get(crate::plugins_tool::PLUGINS_ENABLE),
        Some(&PluginId::new(CORE_PLUGIN))
    );
    let (_, without) = tool_specs(Vec::new(), &[]);
    assert!(!names(&without).contains(&crate::plugins_tool::PLUGINS_ENABLE));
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
