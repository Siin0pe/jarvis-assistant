//! The manifest is what the permission gate reads: every tool listed, the
//! readers read-only and their mails untrusted, every mail sent asked on a
//! card each time; the account is its settings, the password a secret.

use jarvis_protocol::{
    PermissionReason, PluginManifest, PluginPermission, SettingKind, ToolAccess,
};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

#[test]
fn the_readers_read_the_mails_are_untrusted_and_a_send_asks_each_time() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert!(!manifest.plugin.default_enabled);
    for permission in [PluginPermission::Mail, PluginPermission::Network] {
        assert!(manifest.plugin.permissions.contains(&permission));
    }
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<_> = engine
        .tools
        .iter()
        .map(|tool| {
            (
                tool.name.as_str(),
                tool.access,
                tool.untrusted_output,
                tool.confirm,
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("mail.list", ToolAccess::Reads, true, None),
            ("mail.thread", ToolAccess::Reads, true, None),
            (
                "mail.send",
                ToolAccess::Changes,
                false,
                Some(PermissionReason::SendMail)
            ),
        ]
    );
    let settings: Vec<(&str, SettingKind, bool)> = manifest
        .settings
        .iter()
        .map(|setting| (setting.key.as_str(), setting.kind, setting.required))
        .collect();
    assert_eq!(
        settings,
        [
            ("address", SettingKind::Text, true),
            ("password", SettingKind::Secret, true),
            ("username", SettingKind::Text, false),
            ("host", SettingKind::Text, false),
            ("port", SettingKind::Number, false),
            ("smtp_host", SettingKind::Text, false),
            ("smtp_port", SettingKind::Number, false),
        ]
    );
    assert!(PermissionReason::SendMail.this_time_only());
}
