//! The plugin's manifest: the rights the settings show, and the tool
//! policies the permission gate reads (ADR-0007, ADR-0030).

use jarvis_protocol::{Lang, PluginManifest, PluginPermission};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

#[test]
fn the_manifest_declares_the_web_search_plugin() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id.as_str(), "jarvis.websearch");
    assert_eq!(manifest.plugin.name.get(Lang::Fr), "Recherche web");
    assert_eq!(manifest.plugin.version, "0.1.10");
    assert_eq!(manifest.plugin.api, "1");
    assert!(manifest.plugin.default_enabled);
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    // Pages are read anywhere the user asks, so no host list is a claim
    // that would be false: the settings then say it reaches the whole Web.
    assert_eq!(manifest.plugin.hosts, Vec::<String>::new());
}

#[test]
fn every_tool_reads_and_their_output_comes_from_outside() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let engine = manifest.engine.expect("an engine surface");
    assert_eq!(engine.mcp.len(), 1);
    assert_eq!(engine.mcp[0].bin, "jarvis-websearch");

    let policies: Vec<&str> = engine.tools.iter().map(|tool| tool.name.as_str()).collect();
    assert_eq!(
        policies,
        ["websearch.search", "websearch.read", "websearch.query_api"]
    );
    for tool in &engine.tools {
        assert!(tool.access.reads_only(), "{} changes nothing", tool.name);
        assert!(
            tool.untrusted_output,
            "{} returns text from outside (ADR-0030)",
            tool.name
        );
        assert!(tool.summary.is_some(), "{} is announced", tool.name);
    }
}
