//! The manifest is what the permission gate reads: every tool listed, the
//! readers read-only and their mails untrusted, every mail sent asked on a
//! card each time; the account is its settings, the password a secret.

use jarvis_protocol::{
    MailUse, PluginManifest, PluginPermission, SettingKind, SettingValue, ToolAsk, ToolEffect,
};

const MANIFEST: &str = include_str!("../../jarvis-plugin.toml");

#[test]
fn the_readers_read_the_mails_are_untrusted_and_a_send_asks_each_time() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert!(!manifest.plugin.default_enabled);
    // Before, the manifest declared `mail` and `network`; `mail` is retired
    // and the user-chosen server leaves no host to name.
    assert_eq!(manifest.plugin.permissions, [PluginPermission::Network]);
    assert_eq!(manifest.plugin.hosts, Vec::<String>::new());
    let engine = manifest.engine.expect("an engine surface");
    let tools: Vec<_> = engine
        .tools
        .iter()
        .map(|tool| {
            (
                tool.name.as_str(),
                tool.effect,
                tool.untrusted_output,
                tool.mail,
            )
        })
        .collect();
    let read = ToolEffect {
        changes: false,
        reversible: true,
        leaves: true,
        ask: ToolAsk::Never,
    };
    assert_eq!(
        tools,
        [
            ("mail.list", read, true, Some(MailUse::Reads)),
            ("mail.thread", read, true, Some(MailUse::Reads)),
            (
                "mail.send",
                ToolEffect {
                    changes: true,
                    reversible: false,
                    leaves: true,
                    ask: ToolAsk::EachTime,
                },
                false,
                Some(MailUse::Sends)
            ),
        ]
    );
    // The core's guards on mails go by what each tool declares.
    let mails: Vec<_> = engine.tools.iter().map(|tool| tool.mail).collect();
    assert_eq!(
        mails,
        [
            Some(MailUse::Reads),
            Some(MailUse::Reads),
            Some(MailUse::Sends)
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
            ("smtp_security", SettingKind::Choice, false),
        ]
    );
    // An empty port is the chosen encryption's own (587 or 465): a default
    // here would fill it in and hide that.
    let default_of = |key: &str| {
        manifest
            .settings
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.default.clone())
    };
    assert_eq!(default_of("smtp_port"), None);
    assert_eq!(
        default_of("smtp_security"),
        Some(SettingValue::Text("auto".into()))
    );
    assert_eq!(
        engine
            .tools
            .iter()
            .find(|tool| tool.name == "mail.send")
            .expect("the send is declared")
            .effect
            .ask,
        ToolAsk::EachTime
    );
}
