//! Every `plugins/*/jarvis-plugin.toml` of this repository parses and
//! validates: the example a contributor copies is a valid manifest too.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use std::fs;
use std::path::{Path, PathBuf};

use jarvis_protocol::{PluginManifest, Requirements};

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

/// The last segment of each `{/pointer}` of a summary template.
fn arguments(template: &str) -> Vec<&str> {
    template
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .filter_map(|(pointer, _)| pointer.rsplit('/').next())
        .collect()
}

#[test]
fn every_summary_is_worded_in_each_language_and_shows_no_identifier() {
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text).expect("a valid manifest");
        let tools = manifest.engine.iter().flat_map(|engine| &engine.tools);
        for (tool, summary) in tools.filter_map(|tool| Some((tool, tool.summary.as_ref()?))) {
            assert_ne!(summary.en, summary.fr, "{} is worded once", tool.name);
            for template in summary.both() {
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
                assert_ne!(said.en, said.fr, "{} is worded once", tool.name);
                slow.push((tool.name.clone(), said.fr.clone()));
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

/// The core keeps these from answering a question about an attached image
/// (ADR-0126): one left out would show the screen in its place.
#[test]
fn the_tool_that_looks_at_the_screen_says_so() {
    let mut showing = Vec::new();
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a readable manifest");
        let manifest = PluginManifest::from_toml(&text).expect("a valid manifest");
        let tools = manifest.engine.into_iter().flat_map(|engine| engine.tools);
        showing.extend(tools.filter(|tool| tool.shows_screen).map(|tool| tool.name));
    }
    assert_eq!(showing, ["screen.look"]);
}
