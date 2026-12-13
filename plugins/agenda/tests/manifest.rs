//! The manifest is what the permission gate reads: the agenda read-only, a
//! new event asked for when it invites people, a calendar file checked as a
//! path, and nothing that deletes.

use jarvis_protocol::{PermissionReason, PluginManifest, PluginPermission, SettingKind};

const MANIFEST: &str = include_str!("../jarvis-plugin.toml");

/// What one declared tool says: its name, whether it reads, whether its
/// result is untrusted, its paths, its confirm reason and when it applies.
type Declared<'a> = (
    &'a str,
    bool,
    bool,
    Vec<&'a str>,
    Option<PermissionReason>,
    Option<&'a str>,
);

#[test]
fn an_event_that_invites_people_is_asked_for_and_nothing_else_writes_outside() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    assert!(!manifest.plugin.default_enabled);
    for permission in [
        PluginPermission::Agenda,
        PluginPermission::Network,
        PluginPermission::Notify,
    ] {
        assert!(
            manifest.plugin.permissions.contains(&permission),
            "{permission:?}"
        );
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
                tool.paths.iter().map(String::as_str).collect(),
                tool.confirm,
                tool.confirm_when.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        tools,
        [
            ("agenda.list", true, true, vec![], None, None),
            (
                "agenda.create",
                false,
                true,
                vec![],
                Some(PermissionReason::Invite),
                Some("/attendees")
            ),
            ("agenda.free_slots", true, true, vec![], None, None),
            ("agenda.import", false, true, vec!["/path"], None, None),
        ]
    );
    for tool in &engine.tools {
        assert!(tool.summary.is_some(), "{}", tool.name);
        assert!(tool.label.is_some(), "{}", tool.name);
        assert_eq!(tool.always_allow_by, None, "{}", tool.name);
    }
}

#[test]
fn the_password_is_the_only_secret_setting() {
    let manifest = PluginManifest::from_toml(MANIFEST).expect("a valid manifest");
    let secrets: Vec<&str> = manifest
        .settings
        .iter()
        .filter(|setting| setting.kind == SettingKind::Secret)
        .map(|setting| setting.key.as_str())
        .collect();
    assert_eq!(secrets, ["caldav_password"]);
    let keys: Vec<&str> = manifest.settings.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "caldav_url",
            "caldav_username",
            "caldav_password",
            "email",
            "reminder_minutes"
        ]
    );
}
