//! The manifest is what the permission gate reads: every tool listed, only
//! `reminders.list` read-only, an id from a listing for every change of one
//! reminder, a cancel that asks first, and the `notify` right the notice
//! needs.

use jarvis_protocol::{PluginManifest, PluginPermission, ToolAsk};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

/// What one declared tool says: its name, whether it reads and whether its
/// result is untrusted, its id arguments (ADR-0112), and when it asks.
type Declared<'a> = (&'a str, bool, bool, Vec<&'a str>, ToolAsk);

#[test]
fn every_reminder_tool_is_declared_and_only_the_list_reads() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert!(manifest.plugin.default_enabled);
    assert!(
        manifest
            .plugin
            .permissions
            .contains(&PluginPermission::Notify)
    );
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<Declared<'_>> = engine
        .tools
        .iter()
        .map(|tool| {
            (
                tool.name.as_str(),
                !tool.effect.changes,
                tool.untrusted_output,
                tool.ids.iter().map(String::as_str).collect(),
                tool.effect.ask,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("reminders.create", false, false, vec![], ToolAsk::Never),
            ("reminders.list", true, false, vec![], ToolAsk::Never),
            (
                "reminders.update",
                false,
                false,
                vec!["/id"],
                ToolAsk::Never
            ),
            ("reminders.done", false, false, vec!["/id"], ToolAsk::Never),
            (
                "reminders.snooze",
                false,
                false,
                vec!["/id"],
                ToolAsk::Never
            ),
            (
                "reminders.cancel",
                false,
                false,
                vec!["/id"],
                ToolAsk::Default
            ),
        ]
    );
    for tool in &engine.tools {
        // Its data is its own folder: no tool takes a path.
        assert!(tool.paths.is_empty(), "{}", tool.name);
        assert!(tool.hears_request, "{}", tool.name);
        assert!(tool.summary.is_some(), "{}", tool.name);
        assert!(tool.label.is_some(), "{}", tool.name);
    }
}
