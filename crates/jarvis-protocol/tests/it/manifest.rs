//! `jarvis-plugin.toml`: the spec's example parses, each validation rule refuses.

// Every public type of the manifest is reachable from the crate root.
use jarvis_protocol::{DuplicateKind, ManifestError, PathLookup, PermissionReason, PluginManifest};
use jarvis_protocol::{
    EVENT_TYPES, EngineSurface, EventScope, FrontSurface, HookTopic, InterfaceSurface,
    McpServerDecl, PluginMeta, PluginPermission, RadialAction, SettingKind, SettingValue, Widget,
    WidgetSlot, event_scope,
};

#[test]
fn manifest_parts_are_exported_at_the_root() {
    let manifest = PluginManifest::from_toml(EXAMPLE).unwrap();
    let _: &PluginMeta = &manifest.plugin;
    let _: Option<&EngineSurface> = manifest.engine.as_ref();
    let _: Option<&InterfaceSurface> = manifest.interface.as_ref();
    let _: Option<&FrontSurface> = manifest.front.as_ref();
    let _: Option<&[McpServerDecl]> = None;
    let _: Option<&[HookTopic]> = None;
    let _: Option<&[Widget]> = None;
}

/// The example of CDC §6.4, with the optional fields of this design.
const EXAMPLE: &str = r##"
[plugin]
id = "jarvis.websearch"
name = "Recherche web"
description = "Cherche sur le web et lit les pages utiles."
version = "0.1.0"
api = "1"
defaultEnabled = true
permissions = ["network"]
hosts = ["api.search.brave.com"]

[engine]
mcp = [{ name = "search", bin = "jarvis-websearch" }]
skills = "skills/"
hooks = []
tools = [
  { name = "search.save", confirm = "delete_file", confirmWhen = "/overwrite", paths = ["/path"], summary = { en = "Save to {/path}", fr = "Enregistrer dans {/path}" } },
  { name = "search.query", access = "reads", summary = { en = 'Search "{/query}"', fr = "Chercher « {/query} »" } },
]

[front]
widgets = [{ id = "results", entry = "ui/results.js", slot = "panel.right", events = ["tool.result", "listen.state"], commands = ["tool.run"] }]

[interface]
tokens = { accent = "#6FD3F2" }
radial = [
  { id = "ask", label = "Rechercher", action = { prompt = "Cherche sur le web : " } },
  { id = "last", label = "Dernière recherche", action = { tool = "search.query" } },
  { id = "panel", label = "Résultats", action = { widget = "results" } },
]
shortcuts = [{ id = "search-selection", label = "Chercher la sélection", keys = "Ctrl+Shift+S", action = { tool = "search.query" } }]

[[settings]]
key = "region"
label = { en = "Region", fr = "Région" }
kind = "choice"
options = ["fr", "be", "ch"]
default = "fr"

[[settings]]
key = "api_key"
label = { en = "API key", fr = "Clé d'API" }
kind = "secret"
required = true

[[settings]]
key = "max_results"
label = { en = "Maximum results", fr = "Résultats maximum" }
kind = "number"
default = 5
"##;

const MINIMAL: &str = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"Y\"\nversion = \"0.1.0\"\napi = \"1\"\n";

fn with(from: &str, to: &str) -> Result<PluginManifest, ManifestError> {
    let text = EXAMPLE.replacen(from, to, 1);
    assert_ne!(text, EXAMPLE, "replacement `{from}` did not apply");
    PluginManifest::from_toml(&text)
}

#[test]
fn spec_example_parses() {
    let manifest = PluginManifest::from_toml(EXAMPLE).unwrap();
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    assert_eq!(manifest.plugin.hosts, ["api.search.brave.com"]);
    let engine = manifest.engine.unwrap();
    assert_eq!(engine.mcp[0].bin, "jarvis-websearch");
    assert_eq!(engine.hooks, []);
    assert_eq!(engine.tools[0].confirm, Some(PermissionReason::DeleteFile));
    assert!(!engine.tools[0].access.reads_only());
    assert!(engine.tools[1].access.reads_only());
    let interface = manifest.interface.unwrap();
    assert_eq!(
        interface.radial[1].action,
        RadialAction::Tool("search.query".into())
    );
    assert_eq!(manifest.settings[1].kind, SettingKind::Secret);
    assert_eq!(manifest.settings[2].default, Some(SettingValue::Number(5)));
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
    assert_eq!(manifest.plugin.hosts, Vec::<String>::new());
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
        with("hooks = []", "hooks = [\"turn.during\"]"),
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
    assert!(with("0.1.0", "1.2.3-beta.1+build.5").is_ok());
    // SemVer 2.0.0: no leading zero in a number, no empty identifier.
    for bad in [
        "01.2.3",
        "1.02.3",
        "1.2.3-",
        "1.2.3-beta..1",
        "1.2.3+",
        "1.2.3-01",
    ] {
        assert!(
            matches!(with("0.1.0", bad), Err(ManifestError::BadVersion(_))),
            "{bad}"
        );
    }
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
        Err(ManifestError::Duplicate {
            kind: DuplicateKind::Mcp,
            ..
        })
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
        with("\"listen.state\"]", "\"nonsense.event\"]"),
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
fn every_event_has_a_widget_scope() {
    for event in EVENT_TYPES
        .iter()
        .filter(|e| !matches!(**e, "ui.show" | "session.changed"))
    {
        assert!(event_scope(event).is_some(), "{event}");
    }
    assert!(matches!(
        with("\"listen.state\"]", "\"ui.show\"]"),
        Err(ManifestError::UnknownEvent(_))
    ));
    assert_eq!(event_scope("tool.result"), Some(EventScope::OwnCalls));
}

#[test]
fn no_widget_receives_session_changed() {
    assert_eq!(event_scope("session.changed"), None);
    assert!(matches!(
        with("\"listen.state\"]", "\"session.changed\"]"),
        Err(ManifestError::UnknownEvent(_))
    ));
    let with_conversation = EXAMPLE
        .replacen("\"listen.state\"]", "\"session.changed\"]", 1)
        .replacen("[\"network\"]", "[\"network\", \"conversation\"]", 1);
    assert!(matches!(
        PluginManifest::from_toml(&with_conversation),
        Err(ManifestError::UnknownEvent(_))
    ));
}

#[test]
fn conversation_events_need_the_right() {
    let reads_answers = "events = [\"tool.result\", \"turn.delta\", \"listen.state\"]";
    assert!(matches!(
        with(
            "events = [\"tool.result\", \"listen.state\"]",
            reads_answers
        ),
        Err(ManifestError::MissingPermission { .. })
    ));
    let text = EXAMPLE
        .replacen(
            "events = [\"tool.result\", \"listen.state\"]",
            reads_answers,
            1,
        )
        .replacen("[\"network\"]", "[\"network\", \"conversation\"]", 1);
    assert!(PluginManifest::from_toml(&text).is_ok());
}

#[test]
fn widgets_send_only_allowed_commands() {
    assert!(matches!(
        with("commands = [\"tool.run\"]", "commands = [\"memory.clear\"]"),
        Err(ManifestError::ForbiddenCommand(_))
    ));
}

#[test]
fn theme_tokens_are_listed_colors() {
    assert!(matches!(
        with("accent = \"#6FD3F2\"", "accent = \"blue\""),
        Err(ManifestError::BadToken { .. })
    ));
    assert!(matches!(
        with("accent = \"#6FD3F2\"", "font = \"#6FD3F2\""),
        Err(ManifestError::BadToken { .. })
    ));
}

#[test]
fn radial_entries_target_declared_things() {
    assert!(matches!(
        with("tool = \"search.query\"", "tool = \"search.delete\""),
        Err(ManifestError::UnknownTarget { kind: "tool", .. })
    ));
    assert!(matches!(
        with("widget = \"results\"", "widget = \"history\""),
        Err(ManifestError::UnknownTarget { kind: "widget", .. })
    ));
    assert!(matches!(
        with("label = \"Rechercher\"", "label = \" \""),
        Err(ManifestError::EmptyLabel(_))
    ));
    assert!(matches!(
        with("id = \"panel\"", "id = \"ask\""),
        Err(ManifestError::Duplicate { .. })
    ));
}

#[test]
fn settings_match_their_kind() {
    // A default outside the options, a secret with a default, a choice
    // without options, a number given as text.
    for (from, to) in [
        ("default = \"fr\"", "default = \"de\""),
        ("required = true", "default = \"sk-123\""),
        ("options = [\"fr\", \"be\", \"ch\"]\n", ""),
        ("default = 5", "default = \"5\""),
    ] {
        assert!(
            matches!(with(from, to), Err(ManifestError::BadSetting(_))),
            "{to}"
        );
    }
    assert!(matches!(
        with("key = \"api_key\"", "key = \"region\""),
        Err(ManifestError::Duplicate { .. })
    ));
}

#[test]
fn shortcuts_need_a_modifier_and_one_key() {
    for bad in [
        "S",
        "Shift+S",
        "Ctrl+",
        "Ctrl+Ctrl+S",
        "Ctrl+Alt+Enter",
        "Meta+S",
        "Ctrl+F25",
        // Refused by the shell.
        "F9",
        "Shift+F9",
        "Win+Space",
        "Ctrl+F01",
        "Ctrl+Alt+S",
        "Ctrl+Alt+Shift+1",
    ] {
        assert!(
            matches!(
                with("keys = \"Ctrl+Shift+S\"", &format!("keys = \"{bad}\"")),
                Err(ManifestError::BadShortcut(_))
            ),
            "{bad}"
        );
    }
    for good in [
        "Alt+F9",
        "Super+Space",
        "Ctrl+Shift+1",
        "Ctrl+Alt+F24",
        "Ctrl+Alt+Super+S",
    ] {
        assert!(
            with("keys = \"Ctrl+Shift+S\"", &format!("keys = \"{good}\"")).is_ok(),
            "{good}"
        );
    }
    assert!(matches!(
        with(
            "action = { tool = \"search.query\" } }]",
            "action = { tool = \"search.none\" } }]"
        ),
        Err(ManifestError::UnknownTarget { kind: "tool", .. })
    ));
}

#[test]
fn confirm_when_needs_confirm_and_a_pointer() {
    assert!(matches!(
        with(
            "confirmWhen = \"/overwrite\"",
            "confirmWhen = \"overwrite\""
        ),
        Err(ManifestError::BadPointer(_))
    ));
    assert!(matches!(
        with("confirm = \"delete_file\", confirmWhen", "confirmWhen"),
        Err(ManifestError::ConfirmWhenWithoutConfirm(_))
    ));
}

#[test]
fn the_core_id_is_reserved() {
    assert!(matches!(
        with("id = \"jarvis.websearch\"", "id = \"jarvis.core\""),
        Err(ManifestError::BadId(_))
    ));
}

#[test]
fn snake_case_keys_are_refused() {
    // The spec's example wrote `default_enabled`; the manifest is camelCase
    // (ADR-0012), and an old-style key must fail, not be silently ignored.
    assert!(matches!(
        with("defaultEnabled = true", "default_enabled = true"),
        Err(ManifestError::Parse(_))
    ));
}

#[test]
fn path_lookup_parses_in_toml_and_requires_paths_without_confirm() {
    let valid = format!(
        "{MINIMAL}[engine]\nskills = \"skills/\"\ntools = [{{ name = \"x.open\", paths = [\"/path\"], pathLookup = \"spokenFolders\" }}]\n"
    );
    let manifest = PluginManifest::from_toml(&valid).unwrap();
    assert_eq!(
        manifest.engine.unwrap().tools[0].path_lookup,
        Some(PathLookup::SpokenFolders)
    );
    assert!(matches!(
        with(
            "name = \"search.query\"",
            "name = \"search.query\", pathLookup = \"spokenFolders\""
        ),
        Err(ManifestError::PathLookupWithoutPaths(_))
    ));
    assert!(matches!(
        with(
            "paths = [\"/path\"]",
            "paths = [\"/path\"], pathLookup = \"spokenFolders\""
        ),
        Err(ManifestError::SpokenFoldersWithConfirm(_))
    ));
}
