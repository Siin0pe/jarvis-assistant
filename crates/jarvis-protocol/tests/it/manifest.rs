//! `jarvis-plugin.toml`: the spec's example parses, each validation rule refuses.

// Every public type of the manifest is reachable from the crate root.
use jarvis_protocol::{DuplicateKind, ManifestError, PathLookup, PluginManifest, ToolAsk};
use jarvis_protocol::{
    EngineSurface, FrontSurface, McpServerDecl, PluginMeta, PluginPermission, SettingKind,
    SettingValue,
};

#[test]
fn manifest_parts_are_exported_at_the_root() {
    let manifest = PluginManifest::from_toml(EXAMPLE).unwrap();
    let _: &PluginMeta = &manifest.plugin;
    let _: Option<&EngineSurface> = manifest.engine.as_ref();
    let _: Option<&FrontSurface> = manifest.front.as_ref();
    let _: Option<&[McpServerDecl]> = None;
}

/// The example of CDC §6.4, with the optional fields of this design.
const EXAMPLE: &str = r#"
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
tools = [
  { name = "search.save", effect = { changes = true, reversible = false, leaves = false, ask = "default" }, confirmWhen = "/overwrite", paths = ["/path"], summary = { en = "Save to {/path}", fr = "Enregistrer dans {/path}" } },
  { name = "search.query", effect = { changes = false, reversible = true, leaves = false, ask = "never" }, summary = { en = 'Search "{/query}"', fr = "Chercher « {/query} »" } },
]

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
"#;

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
    assert_eq!(engine.tools[0].effect.ask, ToolAsk::Default);
    assert!(engine.tools[0].effect.changes);
    assert!(!engine.tools[1].effect.changes);
    assert_eq!(manifest.settings[1].kind, SettingKind::Secret);
    assert_eq!(manifest.settings[2].default, Some(SettingValue::Number(5)));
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
    let unknown_front =
        format!("{MINIMAL}[engine]\nskills = \"skills/\"\n[front]\nunknown = true\n");
    assert!(matches!(
        PluginManifest::from_toml(&unknown_front),
        Err(ManifestError::Parse(_))
    ));
    for extra in ["[engine]\nunknown = true\n", "[unknown]\n"] {
        assert!(matches!(
            PluginManifest::from_toml(&format!("{MINIMAL}{extra}")),
            Err(ManifestError::Parse(_))
        ));
    }
}

#[test]
fn unknown_values_are_refused() {
    assert!(matches!(
        with("\"network\"", "\"registry\""),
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
    let empty = format!("{MINIMAL}[front]\n[engine]\n");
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
        let result = with("skills/", bad);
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
fn confirm_when_needs_confirm_and_a_pointer() {
    assert!(matches!(
        with(
            "confirmWhen = \"/overwrite\"",
            "confirmWhen = \"overwrite\""
        ),
        Err(ManifestError::BadPointer(_))
    ));
    assert!(matches!(
        with(
            "effect = { changes = true, reversible = false, leaves = false, ask = \"default\" }, confirmWhen",
            "effect = { changes = true, reversible = false, leaves = false, ask = \"never\" }, confirmWhen"
        ),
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

/// A manifest with one account, its rights and hosts.
fn account_manifest(
    permissions: &str,
    hosts: &str,
    accounts: &str,
) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!(
        "[plugin]\nid = \"jarvis.websearch\"\nname = \"Recherche web\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\npermissions = {permissions}\nhosts = {hosts}\n\n{accounts}\n[engine]\nskills = \"skills/\"\n"
    ))
}

const ACCOUNT: &str = r#"[[accounts]]
id = "calendar"
name = { en = "Calendar", fr = "Agenda" }
authorizationUrl = "https://accounts.example/authorize"
tokenUrl = "https://api.example/token"
clientId = "jarvis-example"
scopes = ["events.read", "events.write"]
"#;

#[test]
fn an_account_declares_its_public_client_scopes_and_addresses() {
    let manifest = account_manifest(
        "[\"network\"]",
        "[\"accounts.example\", \"api.example\"]",
        ACCOUNT,
    )
    .unwrap();
    assert_eq!(manifest.accounts.len(), 1);
    let account = &manifest.accounts[0];
    assert_eq!(account.id.as_str(), "calendar");
    assert_eq!(account.name.get(jarvis_protocol::Lang::Fr), "Agenda");
    assert_eq!(account.client_id, "jarvis-example");
    assert_eq!(account.scopes, ["events.read", "events.write"]);
}

#[test]
fn an_account_needs_the_network_right_and_its_declared_hosts() {
    assert!(matches!(
        account_manifest("[]", "[]", ACCOUNT),
        Err(ManifestError::AccountWithoutNetwork(_))
    ));
    assert!(matches!(
        account_manifest("[\"network\"]", "[\"accounts.example\"]", ACCOUNT),
        Err(ManifestError::AccountHostNotDeclared { .. })
    ));
    assert!(matches!(
        account_manifest(
            "[\"network\"]",
            "[]",
            &ACCOUNT.replace(
                "scopes = [\"events.read\", \"events.write\"]",
                "scopes = []"
            )
        ),
        Err(ManifestError::BadAccount(_))
    ));
    assert!(matches!(
        account_manifest(
            "[\"network\"]",
            "[]",
            &ACCOUNT.replace("clientId = \"jarvis-example\"", "clientId = \"\"")
        ),
        Err(ManifestError::BadAccount(_))
    ));
}

#[test]
fn an_account_id_is_declared_once() {
    let twice = format!("{ACCOUNT}\n{ACCOUNT}");
    assert!(matches!(
        account_manifest("[\"network\"]", "[]", &twice),
        Err(ManifestError::Duplicate {
            kind: DuplicateKind::Account,
            ..
        })
    ));
}

#[test]
fn path_lookup_parses_in_toml_and_requires_paths_without_confirm() {
    let valid = format!(
        "{MINIMAL}[engine]\nskills = \"skills/\"\ntools = [{{ name = \"x.open\", effect = {{ changes = true, reversible = true, leaves = false, ask = \"never\" }}, paths = [\"/path\"], pathLookup = \"spokenFolders\" }}]\n"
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
    let confirmed = format!(
        "{MINIMAL}[engine]\nskills = \"skills/\"\ntools = [{{ name = \"x.open\", effect = {{ changes = true, reversible = true, leaves = false, ask = \"default\" }}, paths = [\"/path\"], pathLookup = \"spokenFolders\" }}]\n"
    );
    assert!(matches!(
        PluginManifest::from_toml(&confirmed),
        Err(ManifestError::SpokenFoldersWithConfirm(_))
    ));
}
