//! The manifest is what the permission gate reads: a tool that changes
//! something declared read-only would never be asked (ADR-0084), and a
//! folder missing from `paths` would never be checked (ADR-0028).

use jarvis_protocol::{PathLookup, PermissionReason, PluginManifest};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

type Declared<'a> = (
    &'a str,
    bool,
    Vec<&'a str>,
    Vec<&'a str>,
    Option<PermissionReason>,
);

#[test]
fn only_the_readings_are_read_only_and_the_folder_is_a_checked_path() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<Declared<'_>> = engine
        .tools
        .iter()
        .map(|tool| {
            let paths = tool.paths.iter().map(String::as_str).collect();
            let ids = tool.ids.iter().map(String::as_str).collect();
            (
                tool.name.as_str(),
                tool.access.reads_only(),
                paths,
                ids,
                tool.confirm,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("system.time", true, vec![], vec![], None),
            ("system.calculate", true, vec![], vec![], None),
            ("system.duration", true, vec![], vec![], None),
            ("system.when", true, vec![], vec![], None),
            ("system.disks", true, vec![], vec![], None),
            ("system.machine", true, vec![], vec![], None),
            ("system.programs", true, vec![], vec![], None),
            ("system.volume", true, vec![], vec![], None),
            ("system.set_volume", false, vec![], vec![], None),
            ("system.open_app", false, vec![], vec![], None),
            ("system.open_folder", false, vec!["/path"], vec![], None),
            ("system.place_window", false, vec![], vec!["/id"], None),
            ("system.minimize_all", false, vec![], vec![], None),
            (
                "system.close_window",
                false,
                vec![],
                vec!["/id"],
                Some(PermissionReason::CloseWindow),
            ),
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
        assert_eq!(
            tool.path_lookup,
            (tool.name == "system.open_folder").then_some(PathLookup::SpokenFolders),
            "{}: only folder opening overrides pathLookup in the manifest",
            tool.name
        );
    }
}
