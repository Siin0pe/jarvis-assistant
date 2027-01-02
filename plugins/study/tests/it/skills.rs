//! The skills the model reads: every tool one names is declared by the plugin
//! that serves it, and a sheet the user already has gets its own chain.

use std::collections::BTreeSet;

use jarvis_protocol::PluginManifest;

const COMPLETE_SHEET: &str = include_str!("../../skills/complete-sheet.md");
const REVISION_SHEET: &str = include_str!("../../skills/revision-sheet.md");

/// The manifests of the plugins whose tools the skills name.
const MANIFESTS: [&str; 4] = [
    include_str!("../../jarvis-plugin.toml"),
    include_str!("../../../office/jarvis-plugin.toml"),
    include_str!("../../../files/jarvis-plugin.toml"),
    include_str!("../../../websearch/jarvis-plugin.toml"),
];

/// The prefixes of those plugins' tools.
const PREFIXES: [&str; 7] = [
    "study",
    "office",
    "docx",
    "pptx",
    "xlsx",
    "files",
    "websearch",
];

/// The tool names `text` holds.
fn named(text: &str) -> BTreeSet<&str> {
    text.split(|each: char| !(each.is_ascii_lowercase() || each == '_' || each == '.'))
        .map(|word| word.trim_matches('.'))
        .filter(|word| {
            word.split_once('.')
                .is_some_and(|(prefix, _)| PREFIXES.contains(&prefix))
        })
        .collect()
}

#[test]
fn every_tool_a_skill_names_exists() {
    let declared: BTreeSet<String> = MANIFESTS
        .iter()
        .filter_map(|text| {
            PluginManifest::from_toml(text)
                .expect("a valid manifest")
                .engine
        })
        .flat_map(|engine| engine.tools)
        .map(|tool| tool.name)
        .collect();
    for skill in [COMPLETE_SHEET, REVISION_SHEET] {
        for name in named(skill) {
            assert!(declared.contains(name), "{name} is no tool");
        }
    }
}

#[test]
fn a_sheet_the_user_has_is_read_completed_and_written() {
    let tools = named(COMPLETE_SHEET);
    for name in [
        // Its readers, by kind of file.
        "study.read_course",
        "docx.read_file",
        "files.read",
        // What the courses lack.
        "websearch.search",
        // A Word sheet is changed, any other gives a new one.
        "docx.edit_file",
        "study.write_sheet",
    ] {
        assert!(tools.contains(name), "{name}");
    }
}
