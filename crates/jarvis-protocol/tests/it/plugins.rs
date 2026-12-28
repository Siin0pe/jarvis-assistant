//! Every `plugins/*/jarvis-plugin.toml` of this repository parses and
//! validates: the example a contributor copies is a valid manifest too.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use std::fs;
use std::path::{Path, PathBuf};

use jarvis_protocol::{Lang, PluginManifest, Requirements, ToolAccess};

/// Every plugin manifest of the repository, sorted by path.
fn manifests() -> Vec<PathBuf> {
    let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let mut found: Vec<PathBuf> = fs::read_dir(&plugins)
        .expect("the plugins folder is readable")
        .map(|entry| entry.expect("a readable plugin folder").path())
        .map(|folder| folder.join("jarvis-plugin.toml"))
        .filter(|manifest| manifest.is_file())
        .collect();
    found.sort();
    found
}

#[test]
fn every_plugin_manifest_in_the_repository_parses() {
    let manifests = manifests();
    assert!(
        manifests.len() >= 2,
        "expected the repository's plugins, found {manifests:?}"
    );
    for path in manifests {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text)
            .unwrap_or_else(|err| panic!("{} is not a valid manifest: {err}", path.display()));
        // The activity names what this repository ships in words.
        for tool in manifest.engine.iter().flat_map(|engine| &engine.tools) {
            assert!(tool.label.is_some(), "{} has no label", tool.name);
            // What it changes is told once done (ADR-0132).
            assert_eq!(
                tool.receipt.is_some(),
                tool.access == ToolAccess::Changes,
                "{}: a receipt goes with a change",
                tool.name
            );
        }
    }
}

/// Every table of `value` that holds an English text.
fn language_tables<'a>(value: &'a toml::Value, found: &mut Vec<&'a toml::Table>) {
    match value {
        toml::Value::Table(table) => {
            if table.contains_key(Lang::En.code()) {
                found.push(table);
            }
            for inner in table.values() {
                language_tables(inner, found);
            }
        }
        toml::Value::Array(items) => {
            for inner in items {
                language_tables(inner, found);
            }
        }
        _ => {}
    }
}

/// A manifest may leave a language out and fall back to English; the ones
/// this repository ships do not.
#[test]
fn every_text_of_a_manifest_is_written_in_each_language() {
    let mut read = 0;
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest: toml::Value = toml::from_str(&text).expect("a TOML manifest");
        let mut tables = Vec::new();
        language_tables(&manifest, &mut tables);
        read += tables.len();
        for table in tables {
            for lang in Lang::ALL {
                assert!(
                    table.contains_key(lang.code()),
                    "{}: {table:?} has no {} text",
                    path.display(),
                    lang.code()
                );
            }
        }
    }
    assert!(read > 0, "no text found in the manifests");
}

/// A plain string is accepted for a third-party plugin: the repository's
/// names and descriptions are written in each language.
#[test]
fn every_plugin_name_and_description_is_written_in_each_language() {
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let plugin = PluginManifest::from_toml(&text)
            .expect("a valid manifest")
            .plugin;
        for text in [plugin.name, plugin.description] {
            assert_eq!(
                text.entries().count(),
                Lang::ALL.len(),
                "{}: {text:?}",
                path.display()
            );
        }
    }
}

#[test]
fn every_setting_label_is_worded_in_each_language() {
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text).expect("a valid manifest");
        for setting in &manifest.settings {
            assert_ne!(
                setting.label.get(Lang::En),
                setting.label.get(Lang::Fr),
                "{} is worded once",
                setting.key
            );
        }
    }
}

#[test]
fn every_plugin_a_plugin_needs_is_in_the_repository_and_none_needs_itself() {
    let manifests: Vec<PluginManifest> = manifests()
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).expect("a readable manifest");
            PluginManifest::from_toml(&text).expect("a valid manifest")
        })
        .collect();
    assert_eq!(Requirements::new(&manifests).check(), Ok(()));
}

/// The last segment of each `{/pointer}` of a summary or receipt template.
fn arguments(template: &str) -> Vec<&str> {
    template
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .filter_map(|(pointer, _)| pointer.rsplit('/').next())
        .collect()
}

#[test]
fn every_summary_and_receipt_is_worded_in_each_language_and_shows_no_identifier() {
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text).expect("a valid manifest");
        let tools = manifest.engine.iter().flat_map(|engine| &engine.tools);
        let worded = tools.flat_map(|tool| {
            let texts = tool.summary.iter().chain(&tool.receipt);
            texts.map(move |text| (tool, text))
        });
        for (tool, text) in worded {
            assert_ne!(
                text.get(Lang::En),
                text.get(Lang::Fr),
                "{} is worded once",
                tool.name
            );
            for template in text.values() {
                for argument in arguments(template) {
                    assert!(
                        argument != "id" && !argument.ends_with("Id"),
                        "{}: {template:?} shows an identifier",
                        tool.name
                    );
                }
            }
        }
    }
}

#[test]
fn a_look_at_the_screen_says_its_wait_in_each_language() {
    let mut slow = Vec::new();
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text).expect("a valid manifest");
        for tool in manifest.engine.iter().flat_map(|engine| &engine.tools) {
            if let Some(said) = &tool.slow {
                assert_ne!(
                    said.get(Lang::En),
                    said.get(Lang::Fr),
                    "{} is worded once",
                    tool.name
                );
                slow.push((tool.name.clone(), said.get(Lang::Fr).to_owned()));
            }
        }
    }
    assert!(
        slow.contains(&("screen.look".to_owned(), "Je regarde ton écran.".to_owned())),
        "{slow:?}"
    );
}

/// The core reads an attached file with the tool that opens its kind
/// (ADR-0126): the images and the course's PDF have one, and no kind has two,
/// or turning a function on would change how a file is read.
#[test]
fn each_kind_of_attached_file_has_one_tool_that_opens_it() {
    let mut openers = std::collections::BTreeMap::new();
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text).expect("a valid manifest");
        for tool in manifest.engine.into_iter().flat_map(|engine| engine.tools) {
            for extension in tool.opens {
                let other = openers.insert(extension.clone(), tool.name.clone());
                assert_eq!(other, None, "{extension} is also opened by {}", tool.name);
            }
        }
    }
    for (extension, tool) in [
        ("png", "files.read"),
        ("jpg", "files.read"),
        ("jpeg", "files.read"),
        ("webp", "files.read"),
        ("gif", "files.read"),
        ("bmp", "files.read"),
        ("txt", "files.read"),
        ("csv", "files.read"),
        ("pdf", "study.read_course"),
        ("docx", "docx.read_file"),
        ("xlsx", "xlsx.read_file"),
        ("pptx", "pptx.read_file"),
    ] {
        assert_eq!(
            openers.get(extension).map(String::as_str),
            Some(tool),
            "{extension}"
        );
    }
}
