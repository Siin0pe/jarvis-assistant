//! The names and pointers of `jarvis-plugin.toml` that must not be taken as
//! written.

use jarvis_protocol::{Lang, ManifestError, PluginManifest};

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

#[test]
fn content_by_is_one_key_of_a_deletion_that_holds_nothing_else() {
    let declared = |pointer: &str, confirm: &str, paths: &str| {
        with(
            "confirm = \"send_mail\", alwaysAllowBy = \"/to\"",
            &format!("confirm = \"{confirm}\", paths = {paths}, contentBy = \"{pointer}\""),
        )
    };
    assert!(declared("/withContent", "delete_file", "[\"/path\"]").is_ok());
    for (pointer, confirm, paths) in [
        ("withContent", "delete_file", "[\"/path\"]"),
        ("", "delete_file", "[\"/path\"]"),
        ("/", "delete_file", "[\"/path\"]"),
        ("/a/b", "delete_file", "[\"/path\"]"),
        ("/a~1b", "delete_file", "[\"/path\"]"),
        // The gate would write over the path it checked.
        ("/path", "delete_file", "[\"/path\"]"),
        // Nothing would act on it.
        ("/withContent", "send_mail", "[\"/path\"]"),
        ("/withContent", "delete_file", "[]"),
    ] {
        let result = declared(pointer, confirm, paths);
        assert!(
            matches!(&result, Err(ManifestError::BadPointer(bad)) if bad == pointer),
            "{pointer:?}, {confirm}, {paths} gave {result:?}"
        );
    }
}

#[test]
fn a_tool_label_requires_english_and_refuses_blank_texts() {
    let labelled = |label: &str| {
        with(
            "name = \"x.send\",",
            &format!("name = \"x.send\", {label},"),
        )
    };
    let manifest = labelled("label = { en = \"Send\", fr = \"Envoyer\" }");
    assert!(manifest.is_ok(), "{manifest:?}");
    assert!(labelled("label = { en = \"Send\" }").is_ok());
    for blank in ["en = \" \", fr = \"Envoyer\"", "en = \"Send\", fr = \"\""] {
        let result = labelled(&format!("label = {{ {blank} }}"));
        assert!(
            matches!(&result, Err(ManifestError::EmptyLabel(tool)) if tool == "x.send"),
            "{blank:?} gave {result:?}"
        );
    }
    // English is required, and a language Jarvis does not know is refused.
    assert!(matches!(
        labelled("label = { fr = \"Envoyer\" }"),
        Err(ManifestError::Parse(_))
    ));
    assert!(matches!(
        labelled("label = { en = \"Send\", de = \"Senden\" }"),
        Err(ManifestError::Parse(_))
    ));
}

#[test]
fn a_blank_plugin_name_is_refused() {
    for blank in ["", "  "] {
        let result = with("name = \"X\"", &format!("name = \"{blank}\""));
        assert!(
            matches!(&result, Err(ManifestError::EmptyLabel(id)) if id == "jarvis.x"),
            "{blank:?} gave {result:?}"
        );
    }
}

#[test]
fn a_plugin_name_and_description_are_one_english_string_or_a_text_per_language() {
    let plain = with("name = \"X\"", "name = \"X\"").expect("a plain name");
    assert_eq!(plain.plugin.name.get(Lang::Fr), "X");
    let table = with(
        "description = \"D\"",
        "description = { en = \"D\", fr = \"Une description\" }",
    )
    .expect("a description per language");
    assert_eq!(table.plugin.description.get(Lang::Fr), "Une description");
    assert_eq!(table.plugin.description.get(Lang::En), "D");
    for bad in ["{ fr = \"X\" }", "{ en = \"X\", de = \"X\" }", "1"] {
        assert!(
            matches!(
                with("name = \"X\"", &format!("name = {bad}")),
                Err(ManifestError::Parse(_))
            ),
            "{bad}"
        );
    }
    assert!(matches!(
        with("name = \"X\"", "name = { en = \"X\", fr = \" \" }"),
        Err(ManifestError::EmptyLabel(_))
    ));
}

#[test]
fn a_server_or_widget_name_is_one_slug() {
    for (field, from) in [("mcp", "name = \"server\""), ("widget", "id = \"panel\"")] {
        let key = from.split(' ').next().unwrap_or_default();
        for bad in ["", " ", "a.b"] {
            let result = with(from, &format!("{key} = \"{bad}\""));
            assert!(
                matches!(&result, Err(ManifestError::BadName { field: found, .. }) if *found == field),
                "{field} {bad:?} gave {result:?}"
            );
        }
    }
}

#[test]
fn a_summary_is_checked_in_each_language() {
    let summary = |en: &str, fr: &str| {
        with(
            "alwaysAllowBy = \"/to\" }",
            &format!("alwaysAllowBy = \"/to\", summary = {{ en = \"{en}\", fr = \"{fr}\" }} }}"),
        )
    };
    assert!(summary("Send to {/to}", "Envoyer à {/to}").is_ok());
    for (en, fr) in [
        ("Send to {to}", "Envoyer à {/to}"),
        ("Send to {/to}", "Envoyer à {to}"),
        (" ", "Envoyer à {/to}"),
        ("Send to {/to}", ""),
    ] {
        assert!(
            matches!(summary(en, fr), Err(ManifestError::BadSummary(_))),
            "{en:?} {fr:?}"
        );
    }
}

#[test]
fn a_slow_tool_reads_only_and_says_its_wait_in_both_languages() {
    let slow = |fields: &str| {
        with(
            "name = \"x.send\", confirm = \"send_mail\", alwaysAllowBy = \"/to\"",
            &format!("name = \"x.send\", {fields}"),
        )
    };
    let manifest = slow("access = \"reads\", slow = { en = \"Looking.\", fr = \"Je regarde.\" }");
    let policy = &manifest
        .expect("a valid manifest")
        .engine
        .expect("an engine")
        .tools[0];
    assert_eq!(
        policy.slow.as_ref().map(|slow| slow.get(Lang::Fr)),
        Some("Je regarde.")
    );
    for blank in [
        "en = \" \", fr = \"Je regarde.\"",
        "en = \"Looking.\", fr = \"\"",
    ] {
        let result = slow(&format!("access = \"reads\", slow = {{ {blank} }}"));
        assert!(
            matches!(&result, Err(ManifestError::EmptyLabel(tool)) if tool == "x.send"),
            "{blank:?} gave {result:?}"
        );
    }
    // A tool that changes something has its plan announced already.
    let result = slow("slow = { en = \"Sending.\", fr = \"J'envoie.\" }");
    assert!(
        matches!(&result, Err(ManifestError::SlowAnnounced(tool)) if tool == "x.send"),
        "{result:?}"
    );
}
