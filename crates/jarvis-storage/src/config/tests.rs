//! Tests of the configuration file: defaults, round trips and the keys a
//! file leaves out.

use std::fs;
use std::io;

use super::*;
use jarvis_protocol::{Appearance, Lang, ProfileKind, Shortcuts};

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("local"),
        kind: ProfileKind::Standard,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: None,
        model_id: None,
        mmproj_id: None,
        model_path: None,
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
    // file (access denied): the owner of the file serializes its saves.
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
fn unknown_key_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "unknown_key = 1\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}
