//! Wire contract of the settings and the shortcuts (CDC §6.7). Events are in
//! `contract.rs`, commands in `contract_commands.rs`.

use jarvis_protocol::{CoreSettings, ShortcutAction, ShortcutState, ShortcutStatus, Shortcuts};
use serde_json::json;

#[test]
fn core_settings_refuse_unknown_fields() {
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value["wakeWord"] = json!("Friday");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_listening_delays() {
    // Decided on 2026-12-05 (JAR-105): 8 s after « Jarvis » alone (§6.1),
    // pause after 1 min without speech (EF-28), 20 s of follow-up.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["idleTimeoutMs"], 8_000);
    assert_eq!(value["autoPauseMs"], 60_000);
    assert_eq!(value["followUpMs"], 20_000);
    assert_eq!(value["voiceOutput"], true);
}

#[test]
fn core_settings_wake_on_the_name_by_default() {
    // JAR-151: « Jarvis » wakes him unless the user turns it off.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["wakeWord"], true);
    let mut value = value;
    value.as_object_mut().unwrap().remove("wakeWord");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_cancel_echo_by_default() {
    // JAR-103: on unless the user turns it off for their hardware.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["echoCancellation"], true);
    let mut value = value;
    value.as_object_mut().unwrap().remove("echoCancellation");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_refuse_a_missing_field() {
    // `settings.update` comes from the webview: a field it left out is an
    // error, never a reset to the default. `config.toml` fills its own gaps.
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value.as_object_mut().unwrap().remove("voiceOutput");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_default_shortcuts_are_the_spec_keys() {
    // EF-01, EF-26, EF-27: Ctrl+Space, Ctrl+Shift+P, Ctrl+Shift+S.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(
        value["shortcuts"],
        json!({
            "wake": "Control+Space",
            "pause": "Control+Shift+KeyP",
            "stop": "Control+Shift+KeyS"
        })
    );
    // Every shortcut is required on the wire, as every other setting.
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value["shortcuts"].as_object_mut().unwrap().remove("stop");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn shortcut_action_names() {
    for action in ShortcutAction::ALL {
        assert_eq!(
            serde_json::to_value(action).unwrap(),
            json!(action.as_str())
        );
        // `Shortcuts` has one field per action, by the same name.
        let shortcuts = serde_json::to_value(Shortcuts::default()).unwrap();
        assert_eq!(
            shortcuts[action.as_str()],
            json!(Shortcuts::default().keys(action))
        );
    }
}

#[test]
fn shortcut_status_shape() {
    let status = ShortcutStatus {
        action: ShortcutAction::Stop,
        keys: "Control+Shift+KeyS".into(),
        state: ShortcutState::Unavailable,
    };
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        json!({ "action": "stop", "keys": "Control+Shift+KeyS", "state": "unavailable" })
    );
}
