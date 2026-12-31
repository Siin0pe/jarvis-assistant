//! A manifest that declares a surface or field Jarvis no longer reads is
//! refused, and the error names what to remove.

use jarvis_protocol::{ManifestError, PluginManifest};

const BASE: &str = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n";

fn manifest(extra: &str) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!("{BASE}{extra}"))
}

#[test]
fn retired_surfaces_are_refused_with_their_name() {
    for (expected, extra) in [
        (
            "front.popups",
            "[front]\n[[front.popups]]\nid = \"look\"\nsurface = \"screen_look\"\n",
        ),
        ("front.popups", "[front]\npopups = []\n"),
        (
            "front.widgets",
            "[front]\nwidgets = [{ id = \"w\", entry = \"w.js\", slot = \"panel.left\" }]\n",
        ),
        ("front.widgets", "[front]\nwidgets = []\n"),
        ("interface", "[interface]\n"),
        (
            "interface",
            "[interface]\nshortcuts = [{ id = \"s\", label = \"L\", keys = \"Ctrl+Shift+S\", action = { prompt = \"x\" } }]\n",
        ),
        ("engine.hooks", "[engine]\nhooks = []\n"),
        ("engine.hooks", "[engine]\nhooks = [\"turn.before\"]\n"),
        (
            "engine.tools.liveData",
            "[engine]\ntools = [{ name = \"x.a\", effect = { changes = false, reversible = true, leaves = false, ask = \"never\" } }, { name = \"x.b\", effect = { changes = false, reversible = true, leaves = false, ask = \"never\" }, liveData = true }]\n",
        ),
        (
            "engine.tools.liveData",
            "[engine]\n[[engine.tools]]\nname = \"x.a\"\nliveData = false\n",
        ),
    ] {
        let error = manifest(extra).expect_err(extra);
        assert!(
            matches!(&error, ManifestError::RetiredSurface(surface) if surface.as_str() == expected),
            "{extra}: {error:?}"
        );
        assert!(error.to_string().contains(expected), "{extra}: {error}");
    }
}

#[test]
fn retired_permissions_are_refused_with_the_access_to_declare() {
    for (permission, instead) in [
        ("mail", "network with its hosts"),
        ("agenda", "network with its hosts"),
        ("office", "files"),
    ] {
        let extra = format!("permissions = [\"{permission}\"]\n[engine]\nskills = \"skills/\"\n");
        let error = manifest(&extra).expect_err(permission);
        assert!(
            matches!(
                &error,
                ManifestError::RetiredPermission {
                    permission: name,
                    instead: access,
                } if name.as_str() == permission && *access == instead
            ),
            "{permission}: {error:?}"
        );
        assert!(
            error.to_string().contains(permission),
            "{permission}: {error}"
        );
        assert!(error.to_string().contains(instead), "{permission}: {error}");
    }
}

#[test]
fn a_plugin_window_is_still_a_contribution() {
    let valid = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\nicon = \"icon.svg\"\n[front.window]\npage = \"window/index.html\"\n";
    assert!(PluginManifest::from_toml(valid).is_ok());
}
