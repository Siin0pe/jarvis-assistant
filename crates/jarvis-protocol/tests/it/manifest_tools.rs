//! What a tool of `jarvis-plugin.toml` declares: its neutral effect, the old
//! keys refused, and the checks that depend on the effect (ADR-0116).
#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use jarvis_protocol::{ManifestError, PluginManifest, ToolAsk, ToolEffect};

const PLUGIN: &str = "[plugin]\nid = \"jarvis.files\"\nname = \"Fichiers\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n[engine]\nmcp = [{ name = \"files\", bin = \"jarvis-files\" }]\n";

fn tool(flags: &str) -> Result<PluginManifest, ManifestError> {
    PluginManifest::from_toml(&format!(
        "{PLUGIN}tools = [{{ name = \"files.search\"{flags} }}]\n"
    ))
}

fn effect(flags: &str) -> ToolEffect {
    tool(flags)
        .expect("a valid tool")
        .engine
        .expect("an engine surface")
        .tools[0]
        .effect
}

fn read() -> String {
    ", effect = { changes = false, reversible = true, leaves = false, ask = \"never\" }".to_owned()
}

fn change() -> String {
    ", effect = { changes = true, reversible = true, leaves = false, ask = \"never\" }".to_owned()
}

#[test]
fn each_effect_reads_from_its_four_fields() {
    assert_eq!(
        effect(
            ", effect = { changes = false, reversible = true, leaves = false, ask = \"never\" }"
        ),
        ToolEffect {
            changes: false,
            reversible: true,
            leaves: false,
            ask: ToolAsk::Never,
        }
    );
    assert_eq!(
        effect(
            ", effect = { changes = true, reversible = false, leaves = true, ask = \"each-time\" }"
        ),
        ToolEffect {
            changes: true,
            reversible: false,
            leaves: true,
            ask: ToolAsk::EachTime,
        }
    );
    assert_eq!(
        effect(
            ", effect = { changes = true, reversible = true, leaves = true, ask = \"default\" }"
        )
        .ask,
        ToolAsk::Default
    );
}

#[test]
fn an_absent_or_unreadable_effect_asks_each_time() {
    let cautious = ToolEffect::cautious();
    for flags in [
        "",
        ", effect = \"garbage\"",
        ", effect = { changes = true }",
        ", effect = { changes = \"yes\", reversible = false, leaves = true, ask = \"each-time\" }",
        ", effect = { changes = true, reversible = false, leaves = true, ask = \"sometimes\" }",
        ", effect = { changes = true, reversible = false, leaves = true, ask = \"each-time\", extra = true }",
    ] {
        assert_eq!(effect(flags), cautious, "{flags}");
        assert_eq!(effect(flags).ask, ToolAsk::EachTime, "{flags}");
    }
}

#[test]
fn a_read_only_tool_needs_no_confirmation() {
    for ask in ["never", "default", "each-time"] {
        let flags = format!(
            ", effect = {{ changes = false, reversible = true, leaves = false, ask = \"{ask}\" }}"
        );
        if ask == "never" {
            assert!(tool(&flags).is_ok());
        } else {
            assert!(matches!(
                tool(&flags),
                Err(ManifestError::ReadOnlyConfirm(_))
            ));
        }
    }
}

#[test]
fn a_change_cannot_be_shallow() {
    let flags = format!("{}, shallow = true", change());
    assert!(matches!(tool(&flags), Err(ManifestError::ShallowChange(_))));
    let flags = format!("{}, shallow = true", read());
    assert!(tool(&flags).is_ok());
}

#[test]
fn the_old_keys_are_refused() {
    for old in [
        ", readOnly = true",
        ", shallow = true",
        ", changesNothing = true",
        ", access = \"reads\"",
        ", confirm = \"delete_file\"",
        ", confirm = \"send_mail\"",
    ] {
        assert!(tool(old).is_err(), "{old}");
    }
}

#[test]
fn a_receipt_is_a_template_in_each_language() {
    let told = |flags: &str, en: &str, fr: &str| {
        tool(&format!(
            "{flags}, receipt = {{ en = \"{en}\", fr = \"{fr}\" }}"
        ))
    };
    assert!(told(&change(), "Deleted: {/path}", "Supprimé : {/path}").is_ok());
    for bad in ["", " ", "Supprimé : {path}"] {
        assert!(
            matches!(
                told(&change(), "Deleted", bad),
                Err(ManifestError::BadReceipt(_))
            ),
            "{bad:?}"
        );
    }
    assert!(matches!(
        told(&read(), "Deleted", "Supprimé"),
        Err(ManifestError::ReceiptWithoutChange(_))
    ));
}

#[test]
fn a_wait_sentence_belongs_to_a_read() {
    let slow = ", slow = { en = \"Looking.\", fr = \"Je regarde.\" }";
    assert!(tool(&format!("{}{slow}", read())).is_ok());
    assert!(matches!(
        tool(&format!("{}{slow}", change())),
        Err(ManifestError::SlowAnnounced(_))
    ));
}

#[test]
fn hears_request_is_reserved_to_the_reminders_plugin() {
    // Another plugin may not ask for what the user said (ADR-0182, ADR-0191).
    let refused = tool(&format!("{}, hearsRequest = true", read()));
    assert!(
        matches!(
            &refused,
            Err(ManifestError::HearsRequestReserved { plugin, tool })
                if plugin == "jarvis.files" && tool == "files.search"
        ),
        "{refused:?}"
    );
    // Leaving it out or setting it false stays accepted.
    assert!(!tool("").unwrap().engine.unwrap().tools[0].hears_request);
    assert!(
        !tool(", hearsRequest = false")
            .unwrap()
            .engine
            .unwrap()
            .tools[0]
            .hears_request
    );
    // `jarvis.reminders` may declare it on both reads and changes.
    let reminders = PluginManifest::from_toml(
        "[plugin]\n\
         id = \"jarvis.reminders\"\n\
         name = \"Reminders\"\n\
         description = \"D\"\n\
         version = \"0.1.0\"\n\
         api = \"1\"\n\
         [engine]\n\
         mcp = [{ name = \"reminders\", bin = \"jarvis-reminders\" }]\n\
         tools = [\n\
           { name = \"reminders.list\", effect = { changes = false, reversible = true, leaves = false, ask = \"never\" }, hearsRequest = true },\n\
           { name = \"reminders.create\", effect = { changes = true, reversible = true, leaves = false, ask = \"never\" }, hearsRequest = true },\n\
         ]\n",
    )
    .unwrap();
    let tools = reminders.engine.unwrap().tools;
    assert!(tools.iter().all(|tool| tool.hears_request));
}
