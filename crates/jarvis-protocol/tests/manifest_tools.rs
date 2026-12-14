//! What a tool of `jarvis-plugin.toml` says it does to the data: `readOnly`,
//! `changesNothing` and `confirm` agree (ADR-0107).

use jarvis_protocol::{ManifestError, PluginManifest};

const PLUGIN: &str = "[plugin]\nid = \"jarvis.files\"\nname = \"Fichiers\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n[engine]\nmcp = [{ name = \"files\", bin = \"jarvis-files\" }]\n";

fn tool(flags: &str) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!(
        "{PLUGIN}tools = [{{ name = \"files.search\"{flags} }}]\n"
    ))
}

#[test]
fn a_read_only_tool_needs_no_confirmation() {
    assert!(matches!(
        tool(", confirm = \"delete_file\", readOnly = true"),
        Err(ManifestError::ReadOnlyConfirm(_))
    ));
}

#[test]
fn a_tool_that_changes_nothing_is_neither_read_only_nor_asked() {
    for flags in [
        ", readOnly = true, changesNothing = true",
        ", confirm = \"delete_file\", changesNothing = true",
    ] {
        assert!(
            matches!(tool(flags), Err(ManifestError::ChangesNothingBeside(_))),
            "{flags}"
        );
    }
    let manifest = tool(", changesNothing = true").expect("a read the gate announces");
    let search = &manifest.engine.expect("an engine surface").tools[0];
    assert!(search.changes_nothing && !search.read_only && search.confirm.is_none());
    let plain = tool("").expect("a tool that may change the data");
    assert!(!plain.engine.expect("an engine surface").tools[0].changes_nothing);
}
