//! Tests of the configuration file: defaults, round trips and the keys a
//! file leaves out.

use std::fs;
use std::io;

use super::{
    Config, CoreSettings, ModelProfile, ModelProfileId, PreviousModelsFolder, SavedProfiles,
    StorageError, Theme,
};
use jarvis_protocol::{Appearance, Lang, ModelsFolder, ProfileOrigin, Shortcuts};

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("local"),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

#[test]
fn missing_config_gives_defaults() {
    let temp = tempfile::tempdir().unwrap();
    let config = Config::load(&temp.path().join("config.toml")).unwrap();
    assert_eq!(config, Config::default());
}

#[test]
fn splits_into_the_settings_and_the_saved_profiles() {
    let settings = CoreSettings {
        thinking: true,
        ..CoreSettings::default()
    };
    let config = Config {
        active_profile: Some(ModelProfileId::new("local")),
        settings: settings.clone(),
        profiles: vec![profile()],
        theme: Theme::default(),
        autostart_asked: false,
        onboarding: None,
        custom_model: None,
        models_folder: None,
        previous_models_folder: Vec::new(),
        plugins: std::collections::BTreeMap::new(),
        plugin_settings: std::collections::BTreeMap::new(),
        connections: std::collections::BTreeMap::new(),
    };
    assert_eq!(
        config.into_parts(),
        (
            settings,
            SavedProfiles {
                profiles: vec![profile()],
                active: Some(ModelProfileId::new("local")),
            }
        )
    );
    // A missing file: no profile, none chosen.
    assert_eq!(
        Config::default().into_parts().1,
        SavedProfiles {
            profiles: Vec::new(),
            active: None,
        }
    );
}

#[test]
fn config_round_trips() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let config = Config {
        active_profile: Some(ModelProfileId::new("local")),
        settings: CoreSettings::default(),
        profiles: vec![profile()],
        theme: Theme {
            plugin_id: None,
            appearance: Appearance::Light,
        },
        autostart_asked: true,
        onboarding: None,
        custom_model: None,
        models_folder: None,
        previous_models_folder: Vec::new(),
        plugins: std::collections::BTreeMap::new(),
        plugin_settings: std::collections::BTreeMap::new(),
        connections: std::collections::BTreeMap::new(),
    };
    config.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap(), config);

    // One key style in the whole file: camelCase.
    let text = fs::read_to_string(&path).unwrap();
    for key in ["activeProfile", "idleTimeoutMs", "baseUrl", "ctxSize"] {
        assert!(
            text.contains(key),
            "{key} missing in:
{text}"
        );
    }
    for key in ["active_profile", "base_url", "ctx_size"] {
        assert!(
            !text.contains(key),
            "{key} found in:
{text}"
        );
    }
    let names: Vec<_> = fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["config.toml"], "temporary file left behind");
}

#[test]
fn concurrent_saves_never_corrupt_the_file() {
    // Each save has its own temporary file: two saves at once never
    // write into the same one, so the file is always one save, whole.
    // Windows may refuse a rename while another one replaces the same
    // file (access denied): the owner of the file serialises its saves.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let profiles: Vec<_> = (0..8)
        .map(|writer| Some(ModelProfileId::new(format!("p{writer}"))))
        .collect();
    std::thread::scope(|scope| {
        for profile in &profiles {
            let path = &path;
            scope.spawn(move || {
                let config = Config {
                    active_profile: profile.clone(),
                    ..Config::default()
                };
                for _ in 0..25 {
                    match config.save(path) {
                        Ok(()) => {}
                        Err(StorageError::Io { source, .. })
                            if source.kind() == io::ErrorKind::PermissionDenied => {}
                        Err(err) => panic!("{err}"),
                    }
                }
            });
        }
    });
    let saved = Config::load(&path).unwrap();
    assert!(profiles.contains(&saved.active_profile), "{saved:?}");
    let names: Vec<_> = fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["config.toml"], "temporary file left behind");
}

#[test]
fn a_missing_key_reads_as_its_default_and_a_present_one_is_kept() {
    let full = r#"
[settings]
revision = 3
language = "fr"
idleTimeoutMs = 8000
followUpMs = 6000
thinking = true
autoUpdateCheck = true
reducedMotion = false

[settings.voices]
"#;
    let cases = [
        (
            full,
            CoreSettings {
                revision: 3,
                follow_up_ms: jarvis_protocol::Millis::new(6_000),
                thinking: true,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings]\nlanguage = \"en\"\n",
            CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings]\nvoiceOutput = false\n",
            CoreSettings {
                voice_output: false,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings]\nechoCancellation = false\n",
            CoreSettings {
                echo_cancellation: false,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings]\nwakeWord = false\n",
            CoreSettings {
                wake_word: false,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings]\ntoolSearch = false\n",
            CoreSettings {
                tool_search: false,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings]\nmemory = false\n",
            CoreSettings {
                memory: false,
                ..CoreSettings::default()
            },
        ),
        (
            "[settings.shortcuts]\nwake = \"Alt+Space\"\n",
            CoreSettings {
                shortcuts: Shortcuts {
                    wake: "Alt+Space".into(),
                    ..Shortcuts::default()
                },
                ..CoreSettings::default()
            },
        ),
    ];
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    for (text, expected) in cases {
        fs::write(&path, text).unwrap();
        assert_eq!(Config::load(&path).unwrap().settings, expected, "{text}");
    }
}

#[test]
fn unknown_shortcut_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings.shortcuts]\nmute = \"Alt+KeyM\"\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn a_settings_key_no_setting_reads_is_dropped_and_the_file_loads() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings]\nwakeThreshold = 35\nthinking = true\n").unwrap();
    let config = Config::load(&path).unwrap();
    assert_eq!(
        config.settings,
        CoreSettings {
            thinking: true,
            ..CoreSettings::default()
        }
    );
}

#[test]
fn unknown_settings_key_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings]\nwakeWord = \"Friday\"\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn a_models_folder_is_absolute_ends_in_jarvis_models_and_has_no_parent_step() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let valid = base.join("chosen").join("Jarvis").join("models");
    let folded = base.join("chosen").join("jarvis").join("MODELS");
    assert!(ModelsFolder::parse(valid.to_str().unwrap()).is_ok());
    assert!(ModelsFolder::parse(folded.to_str().unwrap()).is_ok());
    for bad in [
        std::path::PathBuf::from("Jarvis").join("models"),
        base.join("chosen").join("..").join("Jarvis").join("models"),
        base.join("chosen").join("Jarvis").join("other"),
        base.join("chosen").join("Jarvis"),
    ] {
        assert!(
            ModelsFolder::parse(bad.to_str().unwrap()).is_err(),
            "{bad:?} was accepted"
        );
    }
}

#[test]
fn previous_models_folder_reads_text_or_list_and_writes_one_as_text() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let first_path = temp.path().join("a").join("models");
    let second_path = temp.path().join("b").join("Jarvis").join("models");
    let first = PreviousModelsFolder::parse(first_path.to_str().unwrap()).unwrap();
    let second = PreviousModelsFolder::parse(second_path.to_str().unwrap()).unwrap();

    let saved_key = |text: &str| {
        text.parse::<toml::Table>()
            .unwrap()
            .remove("previousModelsFolder")
    };

    // Single string reads into a one-element list and saves back as a string.
    let single = Config {
        previous_models_folder: vec![first.clone()],
        ..Config::default()
    };
    single.save(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        matches!(saved_key(&text), Some(toml::Value::String(_))),
        "{text}"
    );
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![first.clone()]
    );

    // Two entries save as a list and read back in order.
    let many = Config {
        previous_models_folder: vec![first.clone(), second.clone()],
        ..Config::default()
    };
    many.save(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        matches!(saved_key(&text), Some(toml::Value::Array(_))),
        "{text}"
    );
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![first, second]
    );

    // An invalid entry in either form is refused.
    for bad in [
        "previousModelsFolder = \"relative/models\"\n",
        "previousModelsFolder = [\"relative/models\"]\n",
        "previousModelsFolder = 42\n",
    ] {
        fs::write(&path, bad).unwrap();
        assert!(
            matches!(Config::load(&path), Err(StorageError::TomlRead { .. })),
            "accepted: {bad}"
        );
    }
}

#[test]
fn unknown_key_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "unknown_key = 1\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn legacy_beta_configs_with_kind_derive_their_origin() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    // Beta 2 / beta 3 shape: `kind` alongside flat `modelId`, `mmprojId`,
    // `modelPath`, or none of them for a hand-written profile.
    let legacy = r#"
activeProfile = "8gb"

[settings]
language = "fr"

[[profiles]]
name = "8gb"
kind = "light"
baseUrl = "http://127.0.0.1:8080"
model = "Qwen3.5-9B-Q4_K_M.gguf"
mmproj = "mmproj-F16.gguf"
modelId = "qwen3.5-9b-q4-k-m"
mmprojId = "qwen3.5-9b-mmproj"
ctxSize = 32768
local = true

[[profiles]]
name = "custom"
kind = "standard"
baseUrl = "http://127.0.0.1:8080"
model = "local-model.gguf"
modelPath = "/models/local-model.gguf"
ctxSize = 32768
local = true

[[profiles]]
name = "work"
kind = "light"
baseUrl = "http://127.0.0.1:8080"
model = "hand-placed.gguf"
ctxSize = 16384
local = true
"#;
    fs::write(&path, legacy).unwrap();
    let config = Config::load(&path).unwrap();
    assert_eq!(config.active_profile, Some(ModelProfileId::new("8gb")));
    assert_eq!(config.profiles.len(), 3);
    assert_eq!(
        config.profiles[0].origin,
        ProfileOrigin::Catalogue {
            model_id: "qwen3.5-9b-q4-k-m".into(),
            mmproj_id: Some("qwen3.5-9b-mmproj".into()),
        }
    );
    assert_eq!(
        config.profiles[1].origin,
        ProfileOrigin::Brought {
            model_path: "/models/local-model.gguf".into(),
        }
    );
    assert_eq!(config.profiles[2].origin, ProfileOrigin::Manual);
}

#[test]
fn contradictory_or_unknown_profile_keys_are_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let bad_cases = [
        // Both modelId and modelPath.
        r#"
[[profiles]]
name = "bad"
kind = "light"
baseUrl = "http://127.0.0.1:8080"
model = "a.gguf"
modelId = "qwen"
modelPath = "/models/a.gguf"
ctxSize = 32768
local = true
"#,
        // mmprojId without modelId.
        r#"
[[profiles]]
name = "bad"
baseUrl = "http://127.0.0.1:8080"
model = "a.gguf"
mmprojId = "qwen-mmproj"
ctxSize = 32768
local = true
"#,
        // New origin alongside legacy kind.
        r#"
[[profiles]]
name = "bad"
kind = "light"
baseUrl = "http://127.0.0.1:8080"
model = "a.gguf"
ctxSize = 32768
local = true
[profiles.origin]
kind = "manual"
"#,
        // Unknown key in a legacy profile.
        r#"
[[profiles]]
name = "bad"
kind = "light"
baseUrl = "http://127.0.0.1:8080"
model = "a.gguf"
ctxSize = 32768
local = true
extra = 1
"#,
    ];
    for text in bad_cases {
        fs::write(&path, text).unwrap();
        assert!(
            matches!(Config::load(&path), Err(StorageError::TomlRead { .. })),
            "expected refusal for:\n{text}"
        );
    }
}
