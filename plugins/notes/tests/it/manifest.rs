//! The manifest is what the permission gate reads: every tool listed, the
//! readers read-only, a removal asked on a card, the ids named, no right.

use jarvis_protocol::{Lang, PluginManifest, ToolAsk};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

/// What one declared tool says: its name, whether it reads, whether its
/// result is untrusted, when it asks and its id arguments.
type Declared<'a> = (&'a str, bool, bool, ToolAsk, Vec<&'a str>);

#[test]
fn the_plugin_is_off_asks_no_right_and_names_its_ids() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id.as_str(), "jarvis.notes");
    assert_eq!(manifest.plugin.name.get(Lang::Fr), "Mes notes");
    assert!(!manifest.plugin.default_enabled);
    assert_eq!(manifest.plugin.permissions, []);
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<Declared<'_>> = engine
        .tools
        .iter()
        .map(|tool| {
            (
                tool.name.as_str(),
                !tool.effect.changes,
                tool.untrusted_output,
                tool.effect.ask,
                tool.ids.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    let id = || vec!["/id"];
    assert_eq!(
        tools,
        [
            ("notes.add", false, false, ToolAsk::Never, vec![]),
            ("notes.list", true, false, ToolAsk::Never, vec![]),
            ("notes.read", true, false, ToolAsk::Never, id()),
            ("notes.update", false, false, ToolAsk::Never, id()),
            // A note removed asks first (ADR-0112).
            ("notes.remove", false, false, ToolAsk::Default, id()),
        ]
    );
}
