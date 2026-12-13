//! The manifest is what the permission gate reads: every tool listed, the
//! readers read-only, the mails' text untrusted, a sort or its undo and
//! every mail sent asked on a card; the account is its settings, the
//! password a secret.

use jarvis_protocol::{PermissionReason, PluginManifest, PluginPermission, SettingKind};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

/// What one declared tool says: its name, whether it reads, whether its
/// result is untrusted, and its confirm reason.
type Declared<'a> = (&'a str, bool, bool, Option<PermissionReason>);

#[test]
fn the_readers_read_the_mails_are_untrusted_and_a_move_asks() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert!(!manifest.plugin.default_enabled);
    for permission in [PluginPermission::Mail, PluginPermission::Network] {
        assert!(manifest.plugin.permissions.contains(&permission));
    }
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<Declared<'_>> = engine
        .tools
        .iter()
        .map(|tool| {
            (
                tool.name.as_str(),
                tool.read_only,
                tool.untrusted_output,
                tool.confirm,
            )
        })
        .collect();
    let moves = Some(PermissionReason::MoveMail);
    assert_eq!(
        tools,
        [
            ("mail.folders", true, false, None),
            ("mail.list", true, true, None),
            ("mail.thread", true, true, None),
            ("mail.rules", true, false, None),
            ("mail.rule_add", false, false, None),
            ("mail.rule_remove", false, false, None),
            ("mail.sort", false, false, moves),
            ("mail.undo", false, false, moves),
            ("mail.templates", true, false, None),
            ("mail.template_add", false, false, None),
            ("mail.template_remove", false, false, None),
            ("mail.draft", true, true, None),
            ("mail.send", false, false, Some(PermissionReason::SendMail)),
        ]
    );
    let settings: Vec<(&str, SettingKind)> = manifest
        .settings
        .iter()
        .map(|setting| (setting.key.as_str(), setting.kind))
        .collect();
    assert_eq!(
        settings,
        [
            ("host", SettingKind::Text),
            ("port", SettingKind::Number),
            ("username", SettingKind::Text),
            ("password", SettingKind::Secret),
            ("smtp_host", SettingKind::Text),
            ("smtp_port", SettingKind::Number),
            ("address", SettingKind::Text),
        ]
    );
    // A mail sent is asked each time: the card offers no « always ».
    assert!(PermissionReason::SendMail.this_time_only());
}
