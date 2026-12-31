//! The manifest is what the permission gate reads: the readers are read-only,
//! the writers ask on a card, every path is declared, the quiz tools keep
//! their state in memory, and the revision cards are the plugin's own record,
//! shown in its window.

use jarvis_protocol::{PluginIcon, PluginId, PluginManifest, ToolAsk};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

/// A tool as the gate reads it: name, read-only, when it asks, paths,
/// untrusted output.
type Tool<'a> = (&'a str, bool, ToolAsk, Vec<&'a str>, bool);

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
                !tool.effect.changes,
                tool.effect.ask,
                paths,
                tool.untrusted_output,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            (
                "study.read_course",
                true,
                ToolAsk::Never,
                vec!["/path"],
                true
            ),
            (
                "study.write_sheet",
                false,
                ToolAsk::Default,
                vec!["/path"],
                false
            ),
            (
                "study.write_exercises",
                false,
                ToolAsk::Default,
                vec!["/path"],
                false
            ),
            ("study.quiz_start", false, ToolAsk::Never, vec![], false),
            ("study.quiz_answer", false, ToolAsk::Never, vec![], false),
            ("study.quiz_score", true, ToolAsk::Never, vec![], false),
            ("study.decks", true, ToolAsk::Never, vec![], false),
            ("study.cards_due", true, ToolAsk::Never, vec![], false),
            ("study.add_card", false, ToolAsk::Never, vec![], false),
            ("study.review_card", false, ToolAsk::Never, vec![], false),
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

#[test]
fn the_cards_have_a_window_with_the_book_icon() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let window = manifest
        .front
        .and_then(|front| front.window)
        .expect("a window");
    assert_eq!(window.page, "window/index.html");
    assert_eq!(manifest.plugin.icon, Some(PluginIcon::Book));
}
