//! The manifest is what the permission gate reads: a replacement must ask on a
//! card that shows the old and the new text, and the selected text is from
//! outside (ADR-0007, ADR-0030).

use jarvis_protocol::{PermissionReason, PluginManifest, PluginPermission};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

#[test]
fn the_manifest_asks_for_a_replacement_and_keeps_the_selection_untrusted() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id.as_str(), "jarvis.writing");
    // It reads the clipboard and types into whatever application has the
    // focus: the user turns it on.
    assert!(!manifest.plugin.default_enabled);
    assert!(
        manifest
            .plugin
            .permissions
            .contains(&PluginPermission::Clipboard)
    );
    let engine = manifest.engine.expect("an engine surface");
    assert_eq!(engine.tools.len(), 2);
    let tool = |name: &str| {
        engine
            .tools
            .iter()
            .find(|tool| tool.name == name)
            .expect("the tool is declared")
    };
    let read = tool("writing.get_selection");
    assert!(read.access.reads_only());
    assert!(read.untrusted_output);
    assert_eq!(read.confirm, None);
    assert!(read.paths.is_empty(), "{:?}", read.paths);
    let replace = tool("writing.replace_selection");
    assert!(!replace.access.reads_only());
    assert!(!replace.untrusted_output);
    assert_eq!(replace.confirm, Some(PermissionReason::EditDocument));
    assert!(replace.paths.is_empty(), "{:?}", replace.paths);
    // The card shows the old text and the new text, so the user approves the
    // replacement itself.
    let summary = replace.summary.as_ref().expect("a summary");
    for summary in summary.values() {
        assert!(summary.contains("{/original}"), "{summary}");
        assert!(summary.contains("{/text}"), "{summary}");
    }
}
