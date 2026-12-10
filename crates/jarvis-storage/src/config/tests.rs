//! Tests of the configuration file: defaults, round trips and the keys
//! saved before a later version added more.

use super::*;
use jarvis_protocol::{Appearance, Lang, ProfileKind, Shortcuts};

fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("local"),
        kind: ProfileKind::Standard,
        base_url: "http://127.0.0.1:8080".into(),
        model: "model.gguf".into(),
        mmproj: None,
        model_id: None,
        mmproj_id: None,
        model_path: None,
        ctx_size: 32_768,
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
fn reads_a_config_saved_before_the_split_delays() {
    // A file saved before JAR-105: no `autoPauseMs` nor `voiceOutput`.
    // A missing key takes its default; a present one is kept as is.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        r#"
[settings]
revision = 3
language = "fr"
idleTimeoutMs = 8000
followUpMs = 6000
wakeThreshold = 35
thinking = true
autoUpdateCheck = true
reducedMotion = false

[settings.voices]
"#,
    )
    .unwrap();
    let settings = Config::load(&path).unwrap().settings;
    assert_eq!(
        settings,
        CoreSettings {
            revision: 3,
            follow_up_ms: 6_000,
            wake_threshold: 35, // saved: kept, whatever the default
            thinking: true,
            ..CoreSettings::default()
        }
    );
}

#[test]
fn reads_a_config_saved_before_echo_cancellation() {
    // A file saved before JAR-103 has no `echoCancellation`: it is on.
    // One that turns it off keeps it off.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        "[settings]\nlanguage = \"en\"\nvoiceOutput = false\n",
    )
    .unwrap();
    let settings = Config::load(&path).unwrap().settings;
    assert!(settings.echo_cancellation);
    assert!(!settings.voice_output);

    fs::write(&path, "[settings]\nechoCancellation = false\n").unwrap();
    assert!(!Config::load(&path).unwrap().settings.echo_cancellation);
}

#[test]
fn reads_a_config_saved_before_the_wake_word_switch() {
    // A file saved before JAR-151 has no `wakeWord`: the name wakes
    // Jarvis. One that turns it off keeps it off.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings]\nwakeThreshold = 35\n").unwrap();
    assert!(Config::load(&path).unwrap().settings.wake_word);

    fs::write(&path, "[settings]\nwakeWord = false\n").unwrap();
    assert!(!Config::load(&path).unwrap().settings.wake_word);
}

#[test]
fn reads_a_config_saved_before_the_memory_switch() {
    // A file saved before JAR-10 has no `memory`: Jarvis remembers.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings]\nlanguage = \"en\"\n").unwrap();
    assert!(Config::load(&path).unwrap().settings.memory);
    fs::write(&path, "[settings]\nmemory = false\n").unwrap();
    assert!(!Config::load(&path).unwrap().settings.memory);
}

#[test]
fn reads_a_config_saved_before_the_shortcuts() {
    // A file saved before JAR-109 has no `shortcuts`; one edited by
    // hand may hold some of them only.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings]\nlanguage = \"en\"\n").unwrap();
    let settings = Config::load(&path).unwrap().settings;
    assert_eq!(settings.shortcuts, Shortcuts::default());
    assert_eq!(settings.language, Lang::En);

    fs::write(&path, "[settings.shortcuts]\nwake = \"Alt+Space\"\n").unwrap();
    assert_eq!(
        Config::load(&path).unwrap().settings.shortcuts,
        Shortcuts {
            wake: "Alt+Space".into(),
            ..Shortcuts::default()
        }
    );

    // An unknown shortcut is still refused.
    fs::write(&path, "[settings.shortcuts]\nmute = \"Alt+KeyM\"\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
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

#[test]
fn a_permissions_file_without_forbidden_folders_reads_as_empty() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    fs::write(
        &path,
        "revision = 1\nvalidation = \"sensitive\"\nrules = []\nprotectedFolders = []\n",
    )
    .unwrap();
    let settings = load_permissions(&path).unwrap().unwrap();
    assert_eq!(settings.forbidden_folders, Vec::<String>::new());
    // Another missing key is still an error.
    fs::write(&path, "revision = 1\nrules = []\nprotectedFolders = []\n").unwrap();
    assert!(load_permissions(&path).is_err());
}

#[test]
fn a_missing_permissions_file_is_none() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    assert_eq!(load_permissions(&path).unwrap(), None);
}
