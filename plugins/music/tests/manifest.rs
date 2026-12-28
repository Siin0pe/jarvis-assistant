//! The manifest is what the permission gate reads: a title is written by
//! whoever published it, so a step asked for after reading one is flagged
//! (ADR-0030).

use jarvis_protocol::PluginManifest;

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

#[test]
fn only_what_is_playing_is_a_reading_and_a_title_is_text_from_outside() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<(&str, bool, bool)> = engine
        .tools
        .iter()
        .map(|tool| {
            (
                tool.name.as_str(),
                tool.access.reads_only(),
                tool.untrusted_output,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("music.playing", true, true),
            ("music.play", false, true),
            ("music.pause", false, true),
            ("music.next", false, true),
            ("music.previous", false, true),
        ]
    );
}
