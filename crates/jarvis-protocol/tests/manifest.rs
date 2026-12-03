//! `jarvis-plugin.toml`: the spec's example parses, each validation rule refuses.

use jarvis_protocol::plugin::{HookTopic, PluginPermission, WidgetSlot};
use jarvis_protocol::{ManifestError, PluginManifest};

/// The example of CDC §6.4, with the optional fields of this design.
const EXAMPLE: &str = r##"
[plugin]
id = "jarvis.websearch"
name = "Recherche web"
version = "0.1.0"
api = "1"
default_enabled = true
permissions = ["network"]

[engine]
mcp = [{ name = "search", bin = "jarvis-websearch" }]
skills = "skills/"
hooks = ["turn.after"]

[front]
widgets = [{ id = "results", entry = "ui/results.js", slot = "panel.right", events = ["tool.result"] }]

[interface]
tokens = { accent = "#6FD3F2" }
radial = ["websearch.search"]
"##;

#[allow(clippy::expect_used)] // test helper
fn refused(from: &str, to: &str) -> ManifestError {
    let text = EXAMPLE.replacen(from, to, 1);
    assert_ne!(text, EXAMPLE, "replacement `{from}` did not apply");
    PluginManifest::from_toml(&text).expect_err("manifest should be refused")
}

#[test]
fn spec_example_parses() {
    let manifest = PluginManifest::from_toml(EXAMPLE).unwrap();
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    let engine = manifest.engine.unwrap();
    assert_eq!(engine.mcp[0].bin, "jarvis-websearch");
    assert_eq!(engine.hooks, [HookTopic::TurnAfter]);
    assert_eq!(
        manifest.front.unwrap().widgets[0].slot,
        WidgetSlot::PanelRight
    );
}

#[test]
fn minimal_manifest_defaults() {
    let text =
        "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\nversion = \"0.1.0\"\napi = \"1\"\n[engine]\n";
    let manifest = PluginManifest::from_toml(text).unwrap();
    assert!(manifest.plugin.default_enabled);
    assert_eq!(manifest.plugin.permissions, [] as [jarvis_protocol::plugin::PluginPermission; 0]);
}

#[test]
fn unknown_fields_are_refused() {
    assert!(matches!(
        refused("permissions", "permission"),
        ManifestError::Parse(_)
    ));
    assert!(matches!(
        refused("hooks =", "hook ="),
        ManifestError::Parse(_)
    ));
    assert!(matches!(
        refused("[interface]", "[theme]"),
        ManifestError::Parse(_)
    ));
}

#[test]
fn unknown_values_are_refused() {
    assert!(matches!(
        refused("\"network\"", "\"registry\""),
        ManifestError::Parse(_)
    ));
    assert!(matches!(
        refused("panel.right", "panel.top"),
        ManifestError::Parse(_)
    ));
    assert!(matches!(
        refused("turn.after", "turn.during"),
        ManifestError::Parse(_)
    ));
}

#[test]
fn other_api_line_is_refused() {
    assert!(matches!(
        refused("api = \"1\"", "api = \"2\""),
        ManifestError::UnsupportedApi { .. }
    ));
}

#[test]
fn id_needs_the_jarvis_prefix() {
    assert!(matches!(
        refused("jarvis.websearch", "websearch"),
        ManifestError::BadId(_)
    ));
    assert!(matches!(
        refused("jarvis.websearch", "jarvis."),
        ManifestError::BadId(_)
    ));
}

#[test]
fn a_surface_is_required() {
    let text = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\nversion = \"0.1.0\"\napi = \"1\"\n";
    assert!(matches!(
        PluginManifest::from_toml(text).unwrap_err(),
        ManifestError::NoSurface(_)
    ));
}

#[test]
fn duplicate_names_are_refused() {
    let twice = r#"mcp = [{ name = "search", bin = "a" }, { name = "search", bin = "b" }]"#;
    assert!(matches!(
        refused(
            r#"mcp = [{ name = "search", bin = "jarvis-websearch" }]"#,
            twice
        ),
        ManifestError::Duplicate { kind: "mcp", .. }
    ));
}

#[test]
fn paths_stay_inside_the_plugin() {
    assert!(matches!(
        refused("ui/results.js", "../core.js"),
        ManifestError::BadPath(_)
    ));
    assert!(matches!(
        refused("skills/", "/etc"),
        ManifestError::BadPath(_)
    ));
}
