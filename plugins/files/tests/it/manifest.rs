//! The manifest is what the permission gate reads: a mistake here opens a
//! guarded folder (ADR-0028, ADR-0054).

use jarvis_protocol::{PermissionReason, PluginManifest, ToolAccess};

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
            (tool.name.as_str(), tool.access.reads_only(), paths)
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("files.list", true, vec!["/path"]),
            // It goes down into folders: announced, and judged as a change
            // (ADR-0054, ADR-0063).
            ("files.search", false, vec!["/path"]),
            ("files.read", true, vec!["/path"]),
            ("files.write", false, vec!["/path"]),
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
    // read as one that may walk the tree (ADR-0054).
    for tool in &engine.tools {
        assert_eq!(
            tool.access.shallow(),
            tool.name == "files.list",
            "{}",
            tool.name
        );
    }
    // Only the search, which the gate announces, says it changes nothing to
    // the page (ADR-0107).
    for tool in &engine.tools {
        assert_eq!(
            tool.access == ToolAccess::ChangesNothing,
            tool.name == "files.search",
            "{}",
            tool.name
        );
    }
    for tool in &engine.tools {
        let asked = (tool.name == "files.delete").then_some(PermissionReason::DeleteFile);
        assert_eq!(tool.confirm, asked, "{}", tool.name);
        // The gate says whether a folder's content goes too (ADR-0130).
        let by = (tool.name == "files.delete").then_some("/withContent");
        assert_eq!(tool.content_by.as_deref(), by, "{}", tool.name);
        assert!(tool.untrusted_output, "{}", tool.name);
    }
}
