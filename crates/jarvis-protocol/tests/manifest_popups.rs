//! `[[front.popups]]` in `jarvis-plugin.toml` (JAR-169): a plugin declares the
//! surfaces it may show, from the protocol's closed list.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use jarvis_protocol::{
    EVENT_TYPES, EventScope, ManifestError, PluginManifest, PopupSurfaceKind, event_scope,
};

/// A plugin whose only contribution is its popups, `from` replaced by `to`.
fn with(from: &str, to: &str) -> Result<PluginManifest, ManifestError> {
    let text = r#"
[plugin]
id = "jarvis.files"
name = "Fichiers"
description = "D"
version = "0.1.0"
api = "1"

[front]
popups = [
  { id = "changed", surface = "file_change" },
  { id = "found", surface = "sources" },
]
"#;
    assert!(text.contains(from), "{from}");
    PluginManifest::from_toml(&text.replace(from, to))
}

#[test]
fn a_plugin_declares_its_popups_by_surface() {
    let manifest = with("file_change", "file_change").unwrap();
    let popups = manifest.front.unwrap().popups;
    assert_eq!(popups.len(), 2);
    assert_eq!(popups[0].id, "changed");
    assert_eq!(popups[0].surface, PopupSurfaceKind::FileChange);
    assert_eq!(popups[1].surface, PopupSurfaceKind::Sources);
}

#[test]
fn popups_alone_are_a_contribution() {
    // No engine and no widget: the popups are the whole surface.
    assert!(with("sources", "office_changes").is_ok());
}

#[test]
fn a_surface_outside_the_closed_list_is_refused() {
    for bad in ["settings", "FileChange", "file-change", "html", ""] {
        assert!(
            matches!(
                with("\"file_change\"", &format!("\"{bad}\"")),
                Err(ManifestError::Parse(_))
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn a_popup_field_the_protocol_does_not_know_is_refused() {
    assert!(matches!(
        with(
            "{ id = \"found\", surface = \"sources\" }",
            "{ id = \"found\", surface = \"sources\", html = \"<b>\" }"
        ),
        Err(ManifestError::Parse(_))
    ));
}

#[test]
fn two_popups_of_one_id_are_refused() {
    assert!(matches!(
        with("id = \"found\"", "id = \"changed\""),
        Err(ManifestError::Duplicate { kind: "popup", .. })
    ));
}

#[test]
fn a_popup_id_is_one_slug() {
    for bad in ["Changed", "a b", "a.b", ""] {
        assert!(
            matches!(
                with("\"changed\"", &format!("\"{bad}\"")),
                Err(ManifestError::BadName { field: "popup", .. })
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn popup_events_are_known_and_scoped_to_the_plugin_own_calls() {
    for event in ["popup.shown", "popup.closed"] {
        assert!(EVENT_TYPES.contains(&event), "{event}");
        assert_eq!(event_scope(event), Some(EventScope::OwnCalls), "{event}");
    }
}
