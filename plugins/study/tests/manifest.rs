//! The manifest is what the permission gate reads: the reader is read-only,
//! the writer asks on a card, and every path is declared.

use jarvis_protocol::{PermissionReason, PluginId, PluginManifest};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

#[test]
fn every_path_is_declared_and_the_writer_asks() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id, PluginId::new("jarvis.study"));
    assert!(!manifest.plugin.default_enabled);
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<(&str, bool, Option<PermissionReason>, Vec<&str>, bool)> = engine
        .tools
        .iter()
        .map(|tool| {
            let paths = tool.paths.iter().map(String::as_str).collect();
            (
                tool.name.as_str(),
                tool.read_only,
                tool.confirm,
                paths,
                tool.untrusted_output,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("study.read_course", true, None, vec!["/path"], true),
            (
                "study.write_sheet",
                false,
                Some(PermissionReason::EditDocument),
                vec!["/path"],
                false
            ),
        ]
    );
}
