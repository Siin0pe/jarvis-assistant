//! The manifest is what the permission gate reads: a tool that changes
//! something declared read-only would never be asked (ADR-0084), and a
//! folder missing from `paths` would never be checked (ADR-0028).

use jarvis_protocol::PluginManifest;

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

#[test]
fn only_the_readings_are_read_only_and_the_folder_is_a_checked_path() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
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
            ("system.time", true, vec![]),
            ("system.calculate", true, vec![]),
            ("system.duration", true, vec![]),
            ("system.when", true, vec![]),
            ("system.disks", true, vec![]),
            ("system.machine", true, vec![]),
            ("system.programs", true, vec![]),
            ("system.volume", true, vec![]),
            ("system.set_volume", false, vec![]),
            ("system.open_app", false, vec![]),
            ("system.open_folder", false, vec!["/path"]),
        ]
    );
    for tool in &engine.tools {
        assert!(!tool.access.shallow(), "{}", tool.name);
        assert_eq!(
            tool.untrusted_output,
            tool.name == "system.programs",
            "{}: a program's name is written by whoever made it",
            tool.name
        );
    }
}
