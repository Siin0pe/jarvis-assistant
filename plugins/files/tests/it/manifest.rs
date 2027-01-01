//! The manifest is what the permission gate reads: a mistake here opens a
//! guarded folder (ADR-0240).

use jarvis_protocol::{PluginManifest, ToolAsk};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

#[test]
fn every_path_is_declared_and_only_one_level_tools_are_read_only() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert!(!manifest.plugin.default_enabled);
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<(&str, bool, Vec<&str>)> = engine
        .tools
        .iter()
        .map(|tool| {
            let paths = tool.paths.iter().map(String::as_str).collect();
            (tool.name.as_str(), !tool.effect.changes, paths)
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("files.list", true, vec!["/path"]),
            // It goes down into folders: read, but judged on what it may
            // walk as a change (ADR-0240).
            ("files.search", true, vec!["/path"]),
            ("files.read", true, vec!["/path"]),
            ("files.write", false, vec!["/path"]),
            ("files.edit", false, vec!["/path"]),
            ("files.rename", false, vec!["/folder"]),
            ("files.move", false, vec!["/from", "/to"]),
            ("files.delete", false, vec!["/path"]),
            // Its own journal: no path, so read without a question.
            ("files.recent", true, vec![]),
            // The drives' names and space, no file: read without a question.
            ("files.drives", true, vec![]),
        ]
    );
    // Only the listing stays at one folder's level; the gate judges any other
    // read as one that may walk the tree (ADR-0240).
    for tool in &engine.tools {
        assert_eq!(tool.shallow, tool.name == "files.list", "{}", tool.name);
    }
    // The search is a read that still walks the tree, not a shallow one.
    let search = engine
        .tools
        .iter()
        .find(|tool| tool.name == "files.search")
        .expect("the search is declared");
    assert!(!search.effect.changes && !search.shallow);
    for tool in &engine.tools {
        let ask = if tool.name == "files.delete" {
            ToolAsk::Default
        } else {
            ToolAsk::Never
        };
        assert_eq!(tool.effect.ask, ask, "{}", tool.name);
        // The gate says whether a folder's content goes too (ADR-0239).
        let by = (tool.name == "files.delete").then_some("/withContent");
        assert_eq!(tool.content_by.as_deref(), by, "{}", tool.name);
        assert!(tool.untrusted_output, "{}", tool.name);
    }
}
