use jarvis_protocol::{PluginId, ToolCallId};
use serde_json::{Value, json};

use super::*;

fn set(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("t1.1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: SETTINGS_SET.to_owned(),
        arguments,
        decision: None,
        summary: None,
    }
}

/// A new field of `CoreSettings` is not the model's to change until someone
/// puts it in the table, in a category: this test makes them decide.
#[test]
fn every_setting_of_jarvis_has_a_category() {
    let fields = serde_json::to_value(CoreSettings::default()).unwrap();
    for field in fields.as_object().unwrap().keys() {
        let listed = SETTINGS.iter().any(|setting| match setting.target {
            Target::Core(pointer) => pointer.split('/').nth(1) == Some(field.as_str()),
            Target::VoiceOutput => field == "voiceOutput",
            Target::Shortcut(_) => field == "shortcuts",
            Target::Appearance | Target::Profile => false,
        });
        // The revision is the core's own.
        assert!(listed || field == "revision", "{field} has no category");
    }
}

#[test]
fn the_privacy_and_online_settings_need_a_card_and_no_other_does() {
    let asked: Vec<&str> = SETTINGS
        .iter()
        .filter(|setting| setting.needs_card)
        .map(|setting| setting.key)
        .collect();
    assert_eq!(
        asked,
        [
            "echoCancellation",
            "idleTimeoutMs",
            "followUpMs",
            "autoPauseMs",
            "shortcutStop",
            "memory",
            "autoUpdateCheck"
        ]
    );
    assert_eq!(
        needs_card(&set(json!({ "key": "memory", "value": true }))),
        Ok(true)
    );
    assert_eq!(
        needs_card(&set(json!({ "key": "theme", "value": "light" }))),
        Ok(false)
    );
}

#[test]
fn the_models_ceiling_is_ten_times_each_default_delay() {
    let defaults = serde_json::to_value(CoreSettings::default()).unwrap();
    for key in ["idleTimeoutMs", "followUpMs", "autoPauseMs"] {
        let ceiling = defaults[key].as_u64().unwrap() * 10;
        let set_to = |value: u64| change(&json!({ "key": key, "value": value }));
        assert!(set_to(1).is_ok(), "{key}");
        assert!(set_to(ceiling).is_ok(), "{key}");
        let reason = set_to(ceiling + 1).unwrap_err();
        assert!(
            reason.contains(&format!("cannot be above {ceiling}")),
            "{reason}"
        );
        let reason = set_to(0).unwrap_err();
        assert!(reason.contains(&format!("{key} cannot be 0")), "{reason}");
    }
}

#[test]
fn nothing_about_the_permissions_or_the_plugins_can_be_asked() {
    for key in [
        "validation",
        "permissions",
        "rules",
        "protectedFolders",
        "forbiddenFolders",
        "plugins",
        "pluginEnable",
        "revision",
        "shortcuts",
        "voices",
        "Memory",
        "",
    ] {
        let reason = needs_card(&set(json!({ "key": key, "value": "off" }))).unwrap_err();
        assert!(reason.contains("only by the user"), "{key}: {reason}");
    }
}

#[test]
fn a_value_is_read_by_the_settings_own_type() {
    let ok = |key: &str, value: Value| change(&json!({ "key": key, "value": value })).unwrap();
    assert_eq!(
        ok("autoPauseMs", json!(300_000)).value,
        NewValue::Core("/autoPauseMs", json!(300_000))
    );
    assert_eq!(
        ok("theme", json!("light")).value,
        NewValue::Appearance(Appearance::Light)
    );
    ok("inputDevice", Value::Null);
    ok("voiceFr", json!("estelle"));
    // The undo of a first choice: back to no choice.
    ok("voiceFr", Value::Null);
    let chosen = with_core(&CoreSettings::default(), "/voices/fr", &json!("estelle")).unwrap();
    let undone = with_core(&chosen, "/voices/fr", &Value::Null).unwrap();
    assert_eq!(undone.voices, CoreSettings::default().voices);
    ok("quietHours", json!({ "startMin": 1320, "endMin": 420 }));

    for (key, value) in [
        ("wakeWord", json!("false")),
        ("wakeThreshold", json!(300)),
        ("autoPauseMs", json!(-1)),
        ("language", json!("de")),
        ("theme", json!("blue")),
        ("voiceOutput", Value::Null),
        ("voiceFr", json!(3)),
        (
            "quietHours",
            json!({ "startMin": 0, "endMin": 1, "days": 2 }),
        ),
        ("shortcutWake", json!(["Control"])),
    ] {
        let reason = change(&json!({ "key": key, "value": value })).unwrap_err();
        assert!(reason.starts_with(&format!("{key} takes ")), "{reason}");
    }
}

#[test]
fn only_a_key_and_a_value_are_read() {
    for arguments in [
        json!({ "key": "theme" }),
        json!({ "value": "light" }),
        json!({ "key": "theme", "value": "light", "validation": "off" }),
        json!("theme"),
    ] {
        assert!(change(&arguments).is_err(), "{arguments}");
    }
}

#[test]
fn a_plugins_tool_of_the_same_name_is_not_the_cores() {
    let mut other = set(json!({ "key": "validation", "value": "off" }));
    other.plugin_id = PluginId::new("jarvis.files");
    assert!(!is_settings_tool(&other));
    assert_eq!(needs_card(&other), Ok(false));
}
