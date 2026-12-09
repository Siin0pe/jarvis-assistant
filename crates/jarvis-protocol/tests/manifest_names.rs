//! The names and pointers of `jarvis-plugin.toml` that must not be taken as
//! written (JAR-248).

use jarvis_protocol::{ManifestError, PluginManifest};

/// A valid manifest with one server, one tool and one widget, `from` replaced
/// by `to`.
fn with(from: &str, to: &str) -> Result<PluginManifest, ManifestError> {
    let text = r#"
[plugin]
id = "jarvis.x"
name = "X"
description = "D"
version = "0.1.0"
api = "1"

[engine]
mcp = [{ name = "server", bin = "jarvis-x" }]
tools = [{ name = "x.send", confirm = "send_mail", alwaysAllowBy = "/to" }]

[front]
widgets = [{ id = "panel", entry = "ui/panel.js", slot = "panel.right" }]
"#;
    assert!(text.contains(from), "{from}");
    PluginManifest::from_toml(&text.replace(from, to))
}

#[test]
fn always_allow_by_is_a_json_pointer() {
    assert!(with("\"/to\"", "\"/message/to\"").is_ok());
    for bad in ["to", ""] {
        let result = with("\"/to\"", &format!("\"{bad}\""));
        assert!(
            matches!(&result, Err(ManifestError::BadPointer(pointer)) if pointer == bad),
            "{bad:?} gave {result:?}"
        );
    }
}
