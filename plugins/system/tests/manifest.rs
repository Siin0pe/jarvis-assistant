//! The manifest is what the permission gate reads: a tool that changes
//! something declared read-only would never be asked (ADR-0239), and a
//! folder missing from `paths` would never be checked (ADR-0240).

use jarvis_protocol::{PathLookup, PluginManifest, ToolAsk};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

type Declared<'a> = (&'a str, bool, Vec<&'a str>, Vec<&'a str>, ToolAsk);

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
                !tool.effect.changes,
                paths,
                ids,
                tool.effect.ask,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("system.time", true, vec![], vec![], ToolAsk::Never),
            ("system.calculate", true, vec![], vec![], ToolAsk::Never),
            ("system.duration", true, vec![], vec![], ToolAsk::Never),
            ("system.when", true, vec![], vec![], ToolAsk::Never),
            ("system.dates", true, vec![], vec![], ToolAsk::Never),
            ("system.disks", true, vec![], vec![], ToolAsk::Never),
            ("system.machine", true, vec![], vec![], ToolAsk::Never),
            ("system.programs", true, vec![], vec![], ToolAsk::Never),
            ("system.volume", true, vec![], vec![], ToolAsk::Never),
            ("system.set_volume", false, vec![], vec![], ToolAsk::Never),
            ("system.open_app", false, vec![], vec![], ToolAsk::Never),
            (
                "system.open_folder",
                false,
                vec!["/path"],
                vec![],
                ToolAsk::Never
            ),
            (
                "system.place_window",
                false,
                vec![],
                vec!["/id"],
                ToolAsk::Never
            ),
            ("system.minimize_all", false, vec![], vec![], ToolAsk::Never),
            (
                "system.close_window",
                false,
                vec![],
                vec!["/id"],
                ToolAsk::Default,
            ),
        ]
    );
    for tool in &engine.tools {
        assert!(!tool.shallow, "{}", tool.name);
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
