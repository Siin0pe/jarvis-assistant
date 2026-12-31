//! The names and pointers of `jarvis-plugin.toml` that must not be taken as
//! written.

use jarvis_protocol::{Lang, ManifestError, PluginManifest};

/// A valid manifest with one server and one tool, `from` replaced by `to`.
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
tools = [{ name = "x.send", effect = { changes = true, reversible = false, leaves = true, ask = "each-time" }, alwaysAllowBy = "/to" }]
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
    let declared = |pointer: &str, effect: &str, paths: &str| {
        with(
            "effect = { changes = true, reversible = false, leaves = true, ask = \"each-time\" }, alwaysAllowBy = \"/to\"",
            &format!("effect = {effect}, paths = {paths}, contentBy = \"{pointer}\""),
        )
    };
    let delete = "{ changes = true, reversible = false, leaves = false, ask = \"default\" }";
    let send = "{ changes = true, reversible = false, leaves = true, ask = \"each-time\" }";
    assert!(declared("/withContent", delete, "[\"/path\"]").is_ok());
    for (pointer, effect, paths) in [
        ("withContent", delete, "[\"/path\"]"),
        ("", delete, "[\"/path\"]"),
        ("/", delete, "[\"/path\"]"),
        ("/a/b", delete, "[\"/path\"]"),
        ("/a~1b", delete, "[\"/path\"]"),
        // The gate would write over the path it checked.
        ("/path", delete, "[\"/path\"]"),
        // Nothing would act on it.
        ("/withContent", send, "[\"/path\"]"),
        ("/withContent", delete, "[]"),
    ] {
        let result = declared(pointer, effect, paths);
        assert!(
            matches!(&result, Err(ManifestError::BadPointer(bad)) if bad == pointer),
            "{pointer:?}, {effect}, {paths} gave {result:?}"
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
fn a_server_name_is_one_slug() {
    let from = "name = \"server\"";
    let key = from.split(' ').next().unwrap_or_default();
    for bad in ["", " ", "a.b"] {
        let result = with(from, &format!("{key} = \"{bad}\""));
        assert!(
            matches!(&result, Err(ManifestError::BadName { field: found, .. }) if *found == "mcp"),
            "{bad:?} gave {result:?}"
        );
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
            "name = \"x.send\", effect = { changes = true, reversible = false, leaves = true, ask = \"each-time\" }, alwaysAllowBy = \"/to\"",
            &format!("name = \"x.send\", {fields}"),
        )
    };
    let manifest = slow(
        "effect = { changes = false, reversible = true, leaves = false, ask = \"never\" }, slow = { en = \"Looking.\", fr = \"Je regarde.\" }",
    );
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
        let result = slow(&format!(
            "effect = {{ changes = false, reversible = true, leaves = false, ask = \"never\" }}, slow = {{ {blank} }}"
        ));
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
