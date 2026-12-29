use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_protocol::{PluginId, ToolCallId, TurnId};
use serde_json::{Value, json};

use super::{
    Appearance, Arc, CORE_PLUGIN, Change, CoreSettings, NewValue, SETTINGS, SETTINGS_GET,
    SETTINGS_SET, Setting, SettingsControl, SettingsLink, Target, ToolCall, change,
    is_settings_tool, needs_card, run, specs, with_core,
};

fn set(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("t1.1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: SETTINGS_SET.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

fn get(arguments: Value) -> ToolCall {
    ToolCall {
        tool: SETTINGS_GET.to_owned(),
        ..set(arguments)
    }
}

#[derive(Default)]
struct FakeControl {
    reads: AtomicUsize,
    applies: AtomicUsize,
}

#[async_trait]
impl SettingsControl for FakeControl {
    async fn read(&self) -> String {
        self.reads.fetch_add(1, Ordering::SeqCst);
        "ok".to_owned()
    }

    fn current(&self, _setting: &Setting) -> Value {
        json!("now")
    }

    async fn apply(self: Arc<Self>, _turn_id: TurnId, _change: Change) -> Result<String, String> {
        self.applies.fetch_add(1, Ordering::SeqCst);
        Ok("done".to_owned())
    }
}

fn bound() -> (SettingsLink, Arc<FakeControl>) {
    let link = SettingsLink::default();
    let control = Arc::new(FakeControl::default());
    let as_dyn: Arc<dyn SettingsControl> = control.clone();
    link.bind(Arc::downgrade(&as_dyn));
    (link, control)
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
fn the_sensitive_settings_need_a_card_and_no_other_does() {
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
            "autoUpdateCheck",
            "updateChannel"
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
fn a_listening_delay_has_no_ceiling_but_zero_and_unsafe_integers_are_refused() {
    let max_safe = (1_u64 << 53) - 1;
    for key in ["idleTimeoutMs", "followUpMs", "autoPauseMs"] {
        let set_to = |value: u64| change(&json!({ "key": key, "value": value }));
        assert!(set_to(1).is_ok(), "{key}");
        assert!(set_to(u64::from(u32::MAX)).is_ok(), "{key}");
        assert!(set_to(max_safe).is_ok(), "{key}");
        let reason = set_to(0).unwrap_err();
        assert!(reason.contains(&format!("{key} cannot be 0")), "{reason}");
        let expected = format!("{key} is above the maximum safe integer ({max_safe})");
        for too_large in [max_safe + 1, i64::MAX.unsigned_abs(), u64::MAX] {
            let reason = set_to(too_large).unwrap_err();
            assert!(reason.contains(&expected), "{key} {too_large}: {reason}");
        }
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
    ok("updateChannel", json!("beta"));
    ok("functionBar", json!("right"));
    ok("displayMode", json!("windowed"));
    ok("recognitionModel", json!("heavy"));
    ok("screenReading", json!("precise"));
    ok("contextSize", json!("128k"));
    ok("graphics", json!("vulkan"));

    for (key, value) in [
        ("wakeWord", json!("false")),
        ("wakeWord", json!("Off")),
        ("autoPauseMs", json!(-1)),
        ("language", json!("de")),
        ("theme", json!("blue")),
        ("updateChannel", json!({ "beta": null })),
        ("updateChannel", json!("nightly")),
        ("functionBar", json!("bottom")),
        ("displayMode", json!("tiled")),
        ("recognitionModel", json!("huge")),
        ("screenReading", json!("sharp")),
        ("contextSize", json!("64k")),
        ("graphics", json!("Vulkan1")),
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
    for (arguments, why) in [
        (json!({ "key": "theme" }), "missing field `value`"),
        (json!({ "value": "light" }), "missing field `key`"),
        (
            json!({ "key": "theme", "value": "light", "validation": "off" }),
            "unknown field `validation`",
        ),
        (json!("theme"), "invalid type: string \"theme\""),
    ] {
        let reason = change(&arguments).unwrap_err();
        assert!(
            reason.starts_with("settings.set takes a key and a value: ") && reason.contains(why),
            "{arguments}: {reason}"
        );
    }
}

#[test]
fn a_plugins_tool_of_the_same_name_is_not_the_cores() {
    let mut other = set(json!({ "key": "validation", "value": "off" }));
    other.plugin_id = PluginId::new("jarvis.files");
    assert!(!is_settings_tool(&other));
    assert_eq!(needs_card(&other), Ok(false));
}

fn with_tool(mut call: ToolCall, tool: &str) -> ToolCall {
    call.tool = tool.to_owned();
    call
}

#[test]
fn only_the_cores_two_tools_are_the_settings_tools() {
    assert!(is_settings_tool(&get(json!({}))));
    assert!(is_settings_tool(&set(
        json!({ "key": "theme", "value": "light" })
    )));
    assert!(!is_settings_tool(&with_tool(set(json!({})), "ui.show")));
}

#[test]
fn with_core_leaves_a_pointer_it_cannot_place_unchanged() {
    let settings = CoreSettings::default();
    // No slash: not a field of the document.
    assert_eq!(
        with_core(&settings, "language", &json!("en")).unwrap(),
        settings
    );
    // A field below a scalar: nothing to insert into.
    assert_eq!(
        with_core(&settings, "/language/name", &json!("en")).unwrap(),
        settings
    );
    // A value of the wrong type is refused, never defaulted.
    let wrong = with_core(&settings, "/thinking", &json!("yes")).unwrap_err();
    assert!(
        wrong.to_string().contains("invalid type: string \"yes\""),
        "{wrong}"
    );
}

#[tokio::test]
async fn a_link_binds_once_and_runs_through_the_first_answerer() {
    let link = SettingsLink::default();
    assert!(!link.is_bound());
    let first = Arc::new(FakeControl::default());
    let second = Arc::new(FakeControl::default());
    let first_dyn: Arc<dyn SettingsControl> = first.clone();
    link.bind(Arc::downgrade(&first_dyn));
    let second_dyn: Arc<dyn SettingsControl> = second.clone();
    link.bind(Arc::downgrade(&second_dyn));
    assert!(link.is_bound());

    let turn = TurnId::new("t1");
    assert_eq!(
        run(&link, &turn, &get(json!({}))).await,
        Ok("ok".to_owned())
    );
    assert_eq!(first.reads.load(Ordering::SeqCst), 1);
    assert_eq!(
        second.reads.load(Ordering::SeqCst),
        0,
        "the first binding stays"
    );
}

#[tokio::test]
async fn run_refuses_when_nothing_answers_the_settings_tools() {
    let link = SettingsLink::default();
    assert_eq!(
        run(&link, &TurnId::new("t1"), &get(json!({}))).await,
        Err("the settings cannot be reached".to_owned())
    );
}

#[tokio::test]
async fn run_reads_no_argument_and_checks_a_change_before_applying_it() {
    let (link, control) = bound();
    let turn = TurnId::new("t1");
    let err = run(&link, &turn, &get(json!({ "view": "orb" })))
        .await
        .unwrap_err();
    assert!(err.starts_with("settings.get takes no argument: "), "{err}");

    let err = run(
        &link,
        &turn,
        &set(json!({ "key": "validation", "value": "off" })),
    )
    .await
    .unwrap_err();
    assert!(err.contains("only by the user"), "{err}");
    assert_eq!(control.applies.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn run_applies_a_change_through_the_answerer() {
    let (link, control) = bound();
    let outcome = run(
        &link,
        &TurnId::new("t1"),
        &set(json!({ "key": "theme", "value": "light" })),
    )
    .await;
    assert_eq!(outcome, Ok("done".to_owned()));
    assert_eq!(control.applies.load(Ordering::SeqCst), 1);
}

#[test]
fn a_display_mode_that_is_not_a_mode_is_refused_with_the_allowed_values() {
    let allowed = "displayMode takes \"fullscreen\", \"borderless\" or \"windowed\" \
                   (borderless keeps the task bar visible): ";
    for value in ["orb", "maximized", "on"] {
        let reason = change(&json!({ "key": "displayMode", "value": value })).unwrap_err();
        assert!(reason.starts_with(allowed), "{value}: {reason}");
    }
    let theme = change(&json!({ "key": "theme", "value": "blue" })).unwrap_err();
    assert!(theme.contains("\"dark\" or \"light\""), "{theme}");
}

#[test]
fn a_switch_takes_only_true_or_false_and_a_text_keeps_its_words() {
    for value in [true, false] {
        let voice = change(&json!({ "key": "voiceOutput", "value": value })).unwrap();
        assert_eq!(voice.value, NewValue::VoiceOutput(value));
        assert_eq!(voice.after, json!(value));
    }
    for word in ["on", "off"] {
        let err = change(&json!({ "key": "voiceOutput", "value": word })).unwrap_err();
        assert!(
            err.starts_with("voiceOutput takes true or false: "),
            "{word}: {err}"
        );
        // A setting asked on a card shows the value it takes.
        let err = change(&json!({ "key": "memory", "value": word })).unwrap_err();
        assert!(
            err.starts_with("memory takes true or false: "),
            "{word}: {err}"
        );
        // A setting that takes a text keeps it, and the closed ones refuse it.
        assert_eq!(
            change(&json!({ "key": "voiceFr", "value": word }))
                .unwrap()
                .after,
            json!(word)
        );
        for key in ["theme", "idleTimeoutMs", "displayMode"] {
            assert!(
                change(&json!({ "key": key, "value": word })).is_err(),
                "{key} {word}"
            );
        }
    }
    let err = change(&json!({ "key": "voiceOutput", "value": "maybe" })).unwrap_err();
    assert!(
        err.starts_with("voiceOutput takes true or false: "),
        "{err}"
    );
}

#[test]
fn the_descriptions_name_the_voice_and_the_window_so_the_model_changes_them() {
    let [get, set] = specs();
    // Measured on the tools bench (docs/research/core-and-model.md): a
    // setting the description does not name is one the model says it
    // cannot change.
    assert!(set.description.contains("voiceFr") && set.description.contains("voiceEn"));
    assert!(set.description.contains("your voice on/off"));
    assert!(get.description.contains("voices and microphones"));
    // Each mode by the value it takes, so the model needs no settings.get.
    for mode in ["fullscreen", "borderless", "windowed"] {
        change(&json!({ "key": "displayMode", "value": mode })).unwrap();
        assert!(set.description.contains(mode), "{mode}");
    }
    assert!(
        set.description
            .contains("displayMode (fullscreen, borderless, windowed")
    );
    assert!(set.description.contains("not the orb"));
    change(&json!({ "key": "minimalView", "value": true })).unwrap();
    assert!(set.description.contains("minimalView"));
}
