//! The manifest is what the permission gate reads: every tool listed, the
//! readers read-only, a removal asked on a card, the ids named, no right.

use jarvis_protocol::{Lang, PermissionReason, PluginManifest};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

/// What one declared tool says: its name, whether it reads, whether its
/// result is untrusted, its confirm reason and its id arguments.
type Declared<'a> = (&'a str, bool, bool, Option<PermissionReason>, Vec<&'a str>);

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
                tool.access.reads_only(),
                tool.untrusted_output,
                tool.confirm,
                tool.ids.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    let id = || vec!["/id"];
    assert_eq!(
        tools,
        [
            ("notes.add", false, false, None, vec![]),
            ("notes.list", true, false, None, vec![]),
            ("notes.read", true, false, None, id()),
            ("notes.update", false, false, None, id()),
            // A note removed asks first (ADR-0112).
            (
                "notes.remove",
                false,
                false,
                Some(PermissionReason::DeleteData),
                id()
            ),
        ]
    );
}
