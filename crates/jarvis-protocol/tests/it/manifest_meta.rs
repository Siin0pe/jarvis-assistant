//! `jarvis-plugin.toml`'s `[plugin]` lines the settings show: the
//! description under the name, the hosts its network access reaches, the
//! plugins it needs.

use jarvis_protocol::{DuplicateKind, Lang, ManifestError, PluginId, PluginManifest};

/// A manifest with `meta` as the end of its `[plugin]` section.
fn manifest(meta: &str) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!(
        "[plugin]\nid = \"jarvis.websearch\"\nname = \"Recherche web\"\nversion = \"0.1.0\"\napi = \"1\"\n{meta}\n[engine]\nskills = \"skills/\"\n"
    ))
}

#[test]
fn the_description_is_required_and_not_blank() {
    assert!(matches!(manifest(""), Err(ManifestError::Parse(_))));
    assert!(matches!(
        manifest("description = \"  \""),
        Err(ManifestError::NoDescription(id)) if id == "jarvis.websearch"
    ));
    let parsed = manifest("description = \"Cherche sur le web.\"").unwrap();
    assert_eq!(
        parsed.plugin.description.get(Lang::En),
        "Cherche sur le web."
    );
}

#[test]
fn hosts_need_the_network_permission() {
    assert!(matches!(
        manifest("description = \"D\"\nhosts = [\"api.search.brave.com\"]"),
        Err(ManifestError::HostsWithoutNetwork(id)) if id == "jarvis.websearch"
    ));
    let parsed = manifest(
        "description = \"D\"\npermissions = [\"network\"]\nhosts = [\"api.search.brave.com\", \"localhost\"]",
    )
    .unwrap();
    assert_eq!(parsed.plugin.hosts, ["api.search.brave.com", "localhost"]);
}

#[test]
fn hosts_are_lowercase_dns_names() {
    let long_label = "a".repeat(64);
    let long_name = ["a".repeat(63).as_str(); 4].join(".");
    for bad in [
        "",
        "https://api.search.brave.com",
        "api.search.brave.com/v1",
        "api.search.brave.com:443",
        "API.search.brave.com",
        "api..brave.com",
        "-api.brave.com",
        "api-.brave.com",
        "api brave.com",
        // IP literals.
        "127.0.0.1",
        "1.2.3.4",
        "0.0.0.0",
        "127.1",
        "0x7f000001",
        "::1",
        long_label.as_str(),
        long_name.as_str(),
    ] {
        let result = manifest(&format!(
            "description = \"D\"\npermissions = [\"network\"]\nhosts = [\"{bad}\"]"
        ));
        assert!(
            matches!(&result, Err(ManifestError::BadHost(host)) if host == bad),
            "{bad:?} gave {result:?}"
        );
    }
}

/// A manifest of `jarvis.websearch` needing the plugins `requires` lists.
fn requiring(requires: &str) -> Result<PluginManifest, ManifestError> {
    manifest(&format!("description = \"D\"\nrequires = {requires}"))
}

#[test]
fn a_plugin_names_the_plugins_it_needs() {
    let parsed = requiring("[\"jarvis.office\", \"jarvis.files\"]").unwrap();
    assert_eq!(
        parsed.plugin.requires,
        [
            PluginId::new("jarvis.office"),
            PluginId::new("jarvis.files")
        ]
    );
    assert_eq!(
        manifest("description = \"D\"").unwrap().plugin.requires,
        Vec::<PluginId>::new()
    );
}

#[test]
fn a_plugin_that_needs_itself_is_refused() {
    assert!(matches!(
        requiring("[\"jarvis.websearch\"]"),
        Err(ManifestError::RequiresItself(id)) if id == "jarvis.websearch"
    ));
}

#[test]
fn a_plugin_needed_twice_is_refused() {
    assert!(matches!(
        requiring("[\"jarvis.office\", \"jarvis.office\"]"),
        Err(ManifestError::Duplicate { kind: DuplicateKind::Requirement, name }) if name == "jarvis.office"
    ));
}

#[test]
fn a_needed_plugin_is_named_by_its_id() {
    for bad in ["office", "jarvis.", "jarvis.Office", "jarvis.core"] {
        assert!(
            matches!(
                requiring(&format!("[\"{bad}\"]")),
                Err(ManifestError::BadRequirement(id)) if id == bad
            ),
            "{bad}"
        );
    }
}
