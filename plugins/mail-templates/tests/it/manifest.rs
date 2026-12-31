//! The manifest is what the permission gate reads: every tool listed, the
//! readers read-only, nothing asked on a card, no right outside its own file.

use jarvis_protocol::{PluginManifest, ToolAsk};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

/// What one declared tool says: its name, whether it reads, whether its
/// result is untrusted, and whether it has a confirm reason.
type Declared<'a> = (&'a str, bool, bool, bool);

#[test]
fn the_readers_read_and_the_plugin_sends_nothing() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id.as_str(), "jarvis.mail_templates");
    assert!(!manifest.plugin.default_enabled);
    // It reaches nothing outside its own file: the mail leaves through a
    // connection's tool, never through this plugin.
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
                tool.effect.ask != ToolAsk::Never,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("mail_templates.list", true, false, false),
            ("mail_templates.add", false, false, false),
            ("mail_templates.update", false, false, false),
            // A template removed asks first (ADR-0112).
            ("mail_templates.remove", false, false, true),
            ("mail_templates.fill", true, false, false),
        ]
    );
}
