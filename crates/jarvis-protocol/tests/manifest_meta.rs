//! `jarvis-plugin.toml`'s `[plugin]` lines the settings show (JAR-154): the
//! description under the name, the hosts its network access reaches.

use jarvis_protocol::{ManifestError, PluginManifest};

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
    assert_eq!(parsed.plugin.description, "Cherche sur le web.");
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
        // IP literals (JAR-248).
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
