//! The manifest is what the permission gate reads: the readers are read-only,
//! the writers ask on a card, every path is declared, and the quiz tools keep
//! their state in memory.

use jarvis_protocol::{PermissionReason, PluginId, PluginManifest};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

/// A tool as the gate reads it: name, read-only, confirmation, paths,
/// untrusted output.
type Tool<'a> = (&'a str, bool, Option<PermissionReason>, Vec<&'a str>, bool);

#[test]
fn every_path_is_declared_and_every_writer_asks() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert_eq!(manifest.plugin.id, PluginId::new("jarvis.study"));
    assert!(!manifest.plugin.default_enabled);
    // The course open in Word is found with Bureautique's tools.
    assert_eq!(manifest.plugin.requires, [PluginId::new("jarvis.office")]);
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<Tool<'_>> = engine
        .tools
        .iter()
        .map(|tool| {
            let paths = tool.paths.iter().map(String::as_str).collect();
            (
                tool.name.as_str(),
                tool.read_only,
                tool.confirm,
                paths,
                tool.untrusted_output,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("study.read_course", true, None, vec!["/path"], true),
            (
                "study.write_sheet",
                false,
                Some(PermissionReason::EditDocument),
                vec!["/path"],
                false
            ),
            (
                "study.write_exercises",
                false,
                Some(PermissionReason::EditDocument),
                vec!["/path"],
                false
            ),
            ("study.quiz_start", false, None, vec![], false),
            ("study.quiz_answer", false, None, vec![], false),
            ("study.quiz_score", true, None, vec![], false),
        ]
    );
}

#[test]
fn the_exercises_take_one_path_and_the_quiz_none() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let engine = manifest.engine.expect("an engine surface");
    let tool = |name: &str| {
        engine
            .tools
            .iter()
            .find(|tool| tool.name == name)
            .expect("the tool is declared")
    };
    // The correction's path is derived from the exercises', so
    // « always allow » keeps that one value and no other file.
    assert_eq!(tool("study.write_exercises").paths, vec!["/path"]);
    for name in ["study.quiz_start", "study.quiz_answer", "study.quiz_score"] {
        assert!(tool(name).paths.is_empty(), "{name}");
    }
}
