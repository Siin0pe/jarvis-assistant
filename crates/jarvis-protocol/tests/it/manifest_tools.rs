//! What a tool of `jarvis-plugin.toml` says it does to the data: one
//! `access`, and a `confirm` only for a tool that changes something
//! (ADR-0107, ADR-0116).
#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use jarvis_protocol::{ManifestError, PluginManifest, ToolAccess};

const PLUGIN: &str = "[plugin]\nid = \"jarvis.files\"\nname = \"Fichiers\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n[engine]\nmcp = [{ name = \"files\", bin = \"jarvis-files\" }]\n";

fn tool(flags: &str) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!(
        "{PLUGIN}tools = [{{ name = \"files.search\"{flags} }}]\n"
    ))
}

fn access(flags: &str) -> ToolAccess {
    tool(flags)
        .expect("a valid tool")
        .engine
        .expect("an engine surface")
        .tools[0]
        .access
}

#[test]
fn each_access_reads_from_its_name_and_a_change_is_the_default() {
    assert_eq!(access(", access = \"reads\""), ToolAccess::Reads);
    assert_eq!(
        access(", access = \"readsShallow\""),
        ToolAccess::ReadsShallow
    );
    assert_eq!(
        access(", access = \"changesNothing\""),
        ToolAccess::ChangesNothing
    );
    assert_eq!(access(", access = \"changes\""), ToolAccess::Changes);
    assert_eq!(access(""), ToolAccess::Changes);
}

#[test]
fn a_read_only_tool_needs_no_confirmation() {
    for read in ["reads", "readsShallow"] {
        assert!(matches!(
            tool(&format!(", confirm = \"delete_file\", access = \"{read}\"")),
            Err(ManifestError::ReadOnlyConfirm(_))
        ));
    }
}

#[test]
fn a_tool_that_changes_nothing_is_never_asked() {
    assert!(matches!(
        tool(", confirm = \"delete_file\", access = \"changesNothing\""),
        Err(ManifestError::ChangesNothingBeside(_))
    ));
}

#[test]
fn the_old_flags_are_refused() {
    for old in [
        ", readOnly = true",
        ", shallow = true",
        ", changesNothing = true",
    ] {
        assert!(tool(old).is_err(), "{old}");
    }
    assert!(
        tool(", access = \"writes\"").is_err(),
        "an access the gate does not know"
    );
}

#[test]
fn a_receipt_is_a_template_in_each_language() {
    let told =
        |en: &str, fr: &str| tool(&format!(", receipt = {{ en = \"{en}\", fr = \"{fr}\" }}"));
    assert!(told("Deleted: {/path}", "Supprimé : {/path}").is_ok());
    for bad in ["", " ", "Supprimé : {path}"] {
        assert!(
            matches!(told("Deleted", bad), Err(ManifestError::BadReceipt(_))),
            "{bad:?}"
        );
    }
}
