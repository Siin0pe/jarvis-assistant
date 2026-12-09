//! A turn hook in `jarvis-plugin.toml` is refused until something calls it
//! (JAR-207).

use jarvis_protocol::{ManifestError, PluginManifest};

const PLUGIN: &str = "[plugin]\nid = \"jarvis.websearch\"\nname = \"Recherche web\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n[engine]\n";

#[test]
fn turn_hooks_are_refused_until_something_calls_them() {
    // Beside a server, then alone in `[engine]`: the hook is still named as
    // the reason.
    for beside in [
        "mcp = [{ name = \"search\", bin = \"jarvis-websearch\" }]\n",
        "",
    ] {
        let accepted = PluginManifest::from_toml(&format!("{PLUGIN}{beside}hooks = []\n"));
        assert_eq!(accepted.is_ok(), !beside.is_empty(), "{accepted:?}");
        for hook in ["turn.before", "turn.after"] {
            let result =
                PluginManifest::from_toml(&format!("{PLUGIN}{beside}hooks = [\"{hook}\"]\n"));
            assert!(
                matches!(&result, Err(ManifestError::HooksNotCalled(id)) if id == "jarvis.websearch"),
                "{hook}: {result:?}"
            );
        }
    }
}
