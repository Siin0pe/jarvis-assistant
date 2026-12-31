//! `[front.window]`: a plugin's window page, the folder the HUD serves.

use jarvis_protocol::{ManifestError, PluginManifest};

const MINIMAL: &str = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"Y\"\nversion = \"0.1.0\"\napi = \"1\"\n";

/// `MINIMAL` with an icon, which a window needs.
const WITH_ICON: &str = "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"Y\"\nversion = \"0.1.0\"\napi = \"1\"\nicon = \"icon.svg\"\n";

fn window(page: &str) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!("{WITH_ICON}[front.window]\npage = \"{page}\"\n"))
}

#[test]
fn a_window_alone_is_a_contribution() {
    let manifest = window("window/index.html").unwrap();
    let declared = manifest.front.and_then(|front| front.window).unwrap();
    assert_eq!(declared.split(), Some(("window", "index.html")));
}

#[test]
fn a_window_page_is_an_html_file_in_a_folder_of_its_own() {
    for page in [
        "index.html",
        "window/index.js",
        "window/",
        "window/index.HTML",
    ] {
        assert!(
            matches!(window(page), Err(ManifestError::BadWindowPage(_))),
            "{page}"
        );
    }
}

#[test]
fn a_window_page_stays_inside_the_plugin() {
    for page in [
        "../other/index.html",
        "window/../../index.html",
        "C:/x/index.html",
        "/window/index.html",
    ] {
        assert!(
            matches!(window(page), Err(ManifestError::BadPath(_))),
            "{page}"
        );
    }
}

#[test]
fn a_window_takes_no_other_key() {
    let text =
        format!("{WITH_ICON}[front.window]\npage = \"window/index.html\"\nscript = \"x.js\"\n");
    assert!(PluginManifest::from_toml(&text).is_err());
}

#[test]
fn a_window_needs_its_plugin_s_icon() {
    let declared = window("window/index.html").unwrap();
    assert_eq!(declared.plugin.icon, Some("icon.svg".to_owned()));
    let without = format!("{MINIMAL}[front.window]\npage = \"window/index.html\"\n");
    assert!(matches!(
        PluginManifest::from_toml(&without),
        Err(ManifestError::WindowWithoutIcon)
    ));
}

#[test]
fn an_icon_is_an_svg_file_of_the_plugin_s_folder() {
    for icon in [
        "bell",
        ".svg",
        "icon.png",
        "../icon.svg",
        "window/icon.svg",
        "C:icon.svg",
        "<svg/>",
    ] {
        let text =
            format!("{MINIMAL}icon = \"{icon}\"\n[front.window]\npage = \"window/index.html\"\n");
        assert!(
            matches!(
                PluginManifest::from_toml(&text),
                Err(ManifestError::BadIcon(_))
            ),
            "{icon}"
        );
    }
}
