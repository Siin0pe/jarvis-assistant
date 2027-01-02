//! Wire contract of the settings, the permission rules and the shortcuts (CDC §6.7). Events are in
//! `contract.rs`, commands in `contract_commands.rs`.

use jarvis_protocol::{
    Command, CoreSettings, GraphicsChoice, PermissionSettings, RecognitionModel, ScreenReading,
    ShortcutAction, ShortcutState, ShortcutStatus, Shortcuts,
};
use serde_json::json;

#[test]
fn core_settings_refuse_unknown_fields() {
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    value["wakeWord"] = json!("Friday");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_listening_delays() {
    // 8 s after a wake by the shortcut or on screen (§6.1),
    // pause after 1 min without speech (EF-28), 20 s of follow-up.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["idleTimeoutMs"], 8_000);
    assert_eq!(value["autoPauseMs"], 60_000);
    assert_eq!(value["followUpMs"], 20_000);
    assert_eq!(value["voiceOutput"], true);
}

#[test]
fn core_settings_wake_on_the_name_by_default() {
    // "Jarvis" wakes him unless the user turns it off.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["wakeWord"], true);
    let mut value = value;
    value.as_object_mut().unwrap().remove("wakeWord");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_cancel_echo_by_default() {
    // On unless the user turns it off for their hardware.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["echoCancellation"], true);
    let mut value = value;
    value.as_object_mut().unwrap().remove("echoCancellation");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_recognize_with_the_light_model_by_default() {
    // The light model is installed with the listening models; the others
    // are downloaded when chosen.
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["recognitionModel"], "light");
    let mut value = value;
    value["recognitionModel"] = json!("heavy");
    let settings: CoreSettings = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(settings.recognition_model, RecognitionModel::Heavy);
    value["recognitionModel"] = json!("huge");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_read_the_screen_fast_or_precisely_and_nothing_else() {
    // The projector runs on the graphics card: the default reads precisely
    // (ADR-0242).
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["screenReading"], "precise");
    let mut value = value;
    assert_eq!(value["contextSize"], "automatic");
    value["contextSize"] = json!("128k");
    let chosen: CoreSettings = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(chosen.context_size.tokens(), Some(131_072));
    value["screenReading"] = json!("fast");
    let settings: CoreSettings = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(settings.screen_reading, ScreenReading::Fast);
    value["screenReading"] = json!("sharp");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn core_settings_take_a_graphics_choice_and_nothing_else() {
    let mut value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["graphics"], "automatic");
    value["graphics"] = json!("vulkan");
    let settings: CoreSettings = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(settings.graphics, GraphicsChoice::Vulkan);
    // A device of llama-server is not a choice: its number changes with the
    // machine.
    value["graphics"] = json!("Vulkan1");
    assert!(serde_json::from_value::<CoreSettings>(value).is_err());
}

#[test]
fn the_tools_are_searched_by_default() {
    let value = serde_json::to_value(CoreSettings::default()).unwrap();
    assert_eq!(value["toolSearch"], true);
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

#[test]
fn permission_settings_and_rules() {
    let settings: PermissionSettings = serde_json::from_value(json!({
        "revision": 2,
        "rules": [
            { "tool": "files.delete", "effect": "deny" },
            { "tool": "web.search", "effect": "allow" }
        ],
        "protectedFolders": [],
        "forbiddenFolders": [],
        "folderDeletion": false
    }))
    .unwrap();
    assert_eq!(settings.rules[1].tool, "web.search");
    // `permission.update` carries a tool and an effect: a rule on a value is
    // refused, never read as one on the whole tool.
    let on_a_value = json!({
        "type": "permission.update",
        "settings": {
            "revision": 2,
            "rules": [{ "tool": "mail.send", "argument": "/to", "effect": "allow" }],
            "protectedFolders": [],
            "forbiddenFolders": [],
            "folderDeletion": false
        }
    });
    let refused = serde_json::from_value::<Command>(on_a_value).unwrap_err();
    assert!(refused.to_string().contains("argument"), "{refused}");
    // An unknown key is refused.
    let unknown = json!({
        "revision": 2,
        "rules": [],
        "protectedFolders": [],
        "forbiddenFolders": [],
        "folderDeletion": false,
        "unknown": true
    });
    assert!(serde_json::from_value::<PermissionSettings>(unknown).is_err());
}
