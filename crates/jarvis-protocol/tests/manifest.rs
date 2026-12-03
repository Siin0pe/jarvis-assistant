//! `jarvis-plugin.toml`: the spec's example parses, each validation rule refuses.

use jarvis_protocol::plugin::{HookTopic, PluginPermission, WidgetSlot};
use jarvis_protocol::{ManifestError, PermissionReason, PluginManifest};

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
tools = [
  { name = "search.save", confirm = "delete_file", paths = ["/path"], summary = "Enregistrer dans {/path}" },
  { name = "search.query", read_only = true, summary = "Chercher « {/query} »" },
]

[front]
widgets = [{ id = "results", entry = "ui/results.js", slot = "panel.right", events = ["tool.result"] }]

[interface]
tokens = { accent = "#6FD3F2" }
radial = ["websearch.search"]
"##;

const MINIMAL: &str =
    "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\nversion = \"0.1.0\"\napi = \"1\"\n";

fn with(from: &str, to: &str) -> Result<PluginManifest, ManifestError> {
    let text = EXAMPLE.replacen(from, to, 1);
    assert_ne!(text, EXAMPLE, "replacement `{from}` did not apply");
    PluginManifest::from_toml(&text)
}

#[test]
fn spec_example_parses() {
    let manifest = PluginManifest::from_toml(EXAMPLE).unwrap();
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    let engine = manifest.engine.unwrap();
    assert_eq!(engine.mcp[0].bin, "jarvis-websearch");
    assert_eq!(engine.hooks, [HookTopic::TurnAfter]);
    assert_eq!(engine.tools[0].confirm, Some(PermissionReason::DeleteFile));
    assert!(!engine.tools[0].read_only);
    assert!(engine.tools[1].read_only);
    assert_eq!(
        manifest.front.unwrap().widgets[0].slot,
        WidgetSlot::PanelRight
    );
}

#[test]
fn minimal_manifest_defaults() {
    let manifest =
        PluginManifest::from_toml(&format!("{MINIMAL}[engine]\nskills = \"skills/\"\n")).unwrap();
    assert!(manifest.plugin.default_enabled);
    assert_eq!(manifest.plugin.permissions, []);
}

#[test]
fn unknown_fields_are_refused() {
    assert!(matches!(
        with("permissions", "permission"),
        Err(ManifestError::Parse(_))
    ));
    assert!(matches!(
        with("hooks =", "hook ="),
        Err(ManifestError::Parse(_))
    ));
    assert!(matches!(
        with("[interface]", "[theme]"),
        Err(ManifestError::Parse(_))
    ));
}

#[test]
fn unknown_values_are_refused() {
    assert!(matches!(
        with("\"network\"", "\"registry\""),
        Err(ManifestError::Parse(_))
    ));
    assert!(matches!(
        with("panel.right", "panel.top"),
        Err(ManifestError::Parse(_))
    ));
    assert!(matches!(
        with("turn.after", "turn.during"),
        Err(ManifestError::Parse(_))
    ));
    assert!(matches!(
        with("delete_file", "format_disk"),
        Err(ManifestError::Parse(_))
    ));
}

#[test]
fn other_api_line_is_refused() {
    assert!(matches!(
        with("api = \"1\"", "api = \"2\""),
        Err(ManifestError::UnsupportedApi { .. })
    ));
}

#[test]
fn ids_are_slugs() {
    for bad in [
        "websearch",
        "jarvis.",
        "jarvis.../evil",
        "jarvis.Web Search",
    ] {
        assert!(
            matches!(with("jarvis.websearch", bad), Err(ManifestError::BadId(_))),
            "{bad:?}"
        );
    }
}

#[test]
fn binaries_and_tools_are_names() {
    for bad in [r"C:\\Windows\\cmd.exe", "../x", "jarvis.search"] {
        let result = with("bin = \"jarvis-websearch\"", &format!("bin = '{bad}'"));
        assert!(
            matches!(result, Err(ManifestError::BadName { .. })),
            "{bad:?}"
        );
    }
    assert!(matches!(
        with("search.save", "search save"),
        Err(ManifestError::BadName { .. })
    ));
}

#[test]
fn version_must_be_semver() {
    assert!(matches!(
        with("0.1.0", "latest"),
        Err(ManifestError::BadVersion(_))
    ));
    assert!(matches!(
        with("0.1.0", "1.2"),
        Err(ManifestError::BadVersion(_))
    ));
    assert!(with("0.1.0", "0.2.0-beta.1").is_ok());
}

#[test]
fn a_real_contribution_is_required() {
    assert!(matches!(
        PluginManifest::from_toml(MINIMAL),
        Err(ManifestError::NoSurface(_))
    ));
    let empty = format!("{MINIMAL}[front]\n[engine]\n[interface]\n");
    assert!(matches!(
        PluginManifest::from_toml(&empty),
        Err(ManifestError::NoSurface(_))
    ));
}

#[test]
fn duplicate_names_are_refused() {
    let twice = r#"mcp = [{ name = "search", bin = "a" }, { name = "search", bin = "b" }]"#;
    let result = with(
        r#"mcp = [{ name = "search", bin = "jarvis-websearch" }]"#,
        twice,
    );
    assert!(matches!(
        result,
        Err(ManifestError::Duplicate { kind: "mcp", .. })
    ));
}

#[test]
fn paths_stay_inside_the_plugin_on_every_platform() {
    for bad in [
        "../core.js",
        "ui/../../core.js",
        "/etc/x.js",
        r"..\\core.js",
        r"C:\\Windows\\x.js",
        "C:x.js",
        "",
    ] {
        let result = with("ui/results.js", bad);
        assert!(
            matches!(result, Err(ManifestError::BadPath(_))),
            "{bad:?} should be refused"
        );
    }
    assert!(matches!(
        with("skills/", "../shared"),
        Err(ManifestError::BadPath(_))
    ));
}

#[test]
fn widget_events_must_exist() {
    assert!(matches!(
        with("\"tool.result\"]", "\"nonsense.event\"]"),
        Err(ManifestError::UnknownEvent(_))
    ));
}

#[test]
fn tool_paths_are_json_pointers() {
    assert!(matches!(
        with("[\"/path\"]", "[\"path\"]"),
        Err(ManifestError::BadPointer(_))
    ));
}

#[test]
fn summaries_hold_json_pointers() {
    for bad in [
        "Enregistrer dans {path}",
        "Enregistrer dans {/path",
        "Enregistrer dans /path}",
        "Enregistrer {{/path}}",
    ] {
        assert!(
            matches!(
                with("Enregistrer dans {/path}", bad),
                Err(ManifestError::BadSummary(_))
            ),
            "{bad}"
        );
    }
    assert!(with("Enregistrer dans {/path}", "Enregistrer {/path} et {/name}").is_ok());
}

#[test]
fn a_read_only_tool_needs_no_confirmation() {
    assert!(matches!(
        with(
            "confirm = \"delete_file\",",
            "confirm = \"delete_file\", read_only = true,"
        ),
        Err(ManifestError::ReadOnlyConfirm(_))
    ));
}
