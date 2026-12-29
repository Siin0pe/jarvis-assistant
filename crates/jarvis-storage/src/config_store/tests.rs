//! The tests of the configuration store.

use super::{
    Config, ConfigStore, ModelProfileId, PluginId, PluginStore, ProfileStore, SettingsStore,
    ShortcutAction, StoreError, Theme,
};
use jarvis_protocol::{
    CoreSettings, Lang, ModelProfile, ModelsFolder, ModelsPath, PreviousModelsFolder,
    ProfileOrigin, Shortcuts,
};

fn profile(name: &str) -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new(name),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

fn saved_config(path: &std::path::Path) -> Config {
    let config = Config {
        active_profile: None,
        settings: CoreSettings {
            language: Lang::En,
            ..CoreSettings::default()
        },
        profiles: vec![profile("standard"), profile("light")],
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
    config.save(path).unwrap();
    config
}

#[test]
fn records_a_plugin_choice_and_keeps_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "# mine\n[plugins]\n\"jarvis.mail\" = false # why\n").unwrap();
    let store = ConfigStore::new(&path);

    store
        .save_enabled(&PluginId::new("jarvis.echo"), true)
        .unwrap();
    store
        .save_enabled(&PluginId::new("jarvis.mail"), true)
        .unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# mine"), "{text}");
    assert!(!text.contains("settings"), "{text}");
    assert_eq!(
        Config::load(&path).unwrap().plugins,
        [
            (PluginId::new("jarvis.echo"), true),
            (PluginId::new("jarvis.mail"), true),
        ]
        .into()
    );
}

#[test]
fn records_the_active_one_and_keeps_the_rest() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let before = saved_config(&path);
    let store = ConfigStore::new(&path);

    store.save_active(&ModelProfileId::new("light")).unwrap();
    let after = Config::load(&path).unwrap();
    assert_eq!(after.active_profile, Some(ModelProfileId::new("light")));
    // Everything else in the file is kept.
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.profiles, before.profiles);
}

#[test]
fn an_unreadable_file_is_an_error_and_is_kept() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "activeProfile = [").unwrap();
    let store = ConfigStore::new(&path);
    assert!(matches!(
        store.save_active(&ModelProfileId::new("light")),
        Err(StoreError::Write(_))
    ));
    assert!(matches!(
        store.save_voice_output(false),
        Err(StoreError::Write(_))
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "activeProfile = [");
}

#[test]
fn records_made_at_once_all_succeed() {
    // Without the lock, Windows refuses some of the renames.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    saved_config(&path);
    let store = ConfigStore::new(&path);
    std::thread::scope(|scope| {
        for name in ["standard", "light"].iter().cycle().take(16) {
            let store = &store;
            scope.spawn(move || {
                for _ in 0..10 {
                    store.save_active(&ModelProfileId::new(*name)).unwrap();
                }
            });
        }
    });
    assert!(Config::load(&path).unwrap().active_profile.is_some());
}

#[test]
fn records_the_voice_output_and_keeps_the_rest() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let before = saved_config(&path);
    let store = ConfigStore::new(&path);

    store.save_voice_output(false).unwrap();
    let after = Config::load(&path).unwrap();
    assert!(!after.settings.voice_output);
    assert_eq!(
        after.settings,
        CoreSettings {
            voice_output: false,
            ..before.settings
        }
    );
    assert_eq!(after.profiles, before.profiles);

    store.save_voice_output(true).unwrap();
    assert!(Config::load(&path).unwrap().settings.voice_output);
}

#[test]
fn a_record_keeps_the_comments_and_the_keys_left_out() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let written = "# My Jarvis\n\n[settings]\n# Answers in English.\nlanguage = \"en\"\n";
    std::fs::write(&path, written).unwrap();
    let store = ConfigStore::new(&path);

    store.save_voice_output(false).unwrap();
    store.save_active(&ModelProfileId::new("light")).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        "activeProfile = \"light\"\n# My Jarvis\n\n[settings]\n# Answers in English.\n\
         language = \"en\"\nvoiceOutput = false\n"
    );
}

#[test]
fn a_record_keeps_the_comment_above_the_active_profile() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "# the profile I use\nactiveProfile = \"standard\"\n\n[settings]\nlanguage = \"en\"\n",
    )
    .unwrap();

    ConfigStore::new(&path)
        .save_active(&ModelProfileId::new("light"))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("# the profile I use\nactiveProfile = \"light\"\n"),
        "{text}"
    );
}

#[test]
fn a_record_keeps_the_comment_above_the_voice_output() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "[settings]\n# he asked me to stay quiet at night\nvoiceOutput = true\n",
    )
    .unwrap();

    ConfigStore::new(&path).save_voice_output(false).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# he asked me to stay quiet at night\nvoiceOutput = false\n"),
        "{text}"
    );
}

#[test]
fn a_shortcut_record_keeps_the_comment_above_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "[settings]\n\n[settings.shortcuts]\n# my own keys\npause = \"Alt+Shift+KeyP\"\n",
    )
    .unwrap();

    ConfigStore::new(&path)
        .save_shortcut(ShortcutAction::Pause, "Control+KeyP")
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("# my own keys\npause = \"Control+KeyP\"\n"),
        "{text}"
    );
}

#[test]
fn a_record_keeps_the_comment_above_the_autostart_answer() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(
        &path,
        "# I answered when it first started\nautostartAsked = false\n[settings]\nlanguage = \"en\"\n",
    )
    .unwrap();

    ConfigStore::new(&path).save_autostart_asked().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("# I answered when it first started\nautostartAsked = true\n"),
        "{text}"
    );
}

#[test]
fn a_record_in_a_missing_file_creates_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    ConfigStore::new(&path).save_voice_output(false).unwrap();
    assert!(!Config::load(&path).unwrap().settings.voice_output);
}

#[test]
fn a_record_in_an_inline_settings_table_stays_inline() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "settings = { language = \"en\" }\n").unwrap();
    ConfigStore::new(&path).save_voice_output(false).unwrap();
    let config = Config::load(&path).unwrap();
    assert!(!config.settings.voice_output);
    assert_eq!(config.settings.language, Lang::En);
}

#[test]
fn records_the_answer_about_the_start_with_the_computer() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "# My Jarvis\n[settings]\nlanguage = \"en\"\n").unwrap();
    assert!(!Config::load(&path).unwrap().autostart_asked);

    ConfigStore::new(&path).save_autostart_asked().unwrap();
    assert!(Config::load(&path).unwrap().autostart_asked);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "autostartAsked = true\n# My Jarvis\n[settings]\nlanguage = \"en\"\n"
    );
}

#[test]
fn records_one_shortcut_and_keeps_the_rest() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let written = "# My Jarvis\n[settings]\nlanguage = \"en\"\n";
    std::fs::write(&path, written).unwrap();
    let store = ConfigStore::new(&path);

    store
        .save_shortcut(ShortcutAction::Pause, "Alt+Shift+KeyP")
        .unwrap();
    store
        .save_shortcut(ShortcutAction::Wake, "Alt+Space")
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        "# My Jarvis\n[settings]\nlanguage = \"en\"\n\n[settings.shortcuts]\n\
         pause = \"Alt+Shift+KeyP\"\nwake = \"Alt+Space\"\n"
    );
    // The shortcut left out keeps following the default.
    let settings = Config::load(&path).unwrap().settings;
    assert_eq!(
        settings.shortcuts,
        Shortcuts {
            wake: "Alt+Space".into(),
            pause: "Alt+Shift+KeyP".into(),
            ..Shortcuts::default()
        }
    );
    assert_eq!(settings.language, Lang::En);
}

#[test]
fn a_shortcut_recorded_in_a_missing_or_inline_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let store = ConfigStore::new(&path);
    store
        .save_shortcut(ShortcutAction::Stop, "Alt+KeyS")
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[settings.shortcuts]\nstop = \"Alt+KeyS\"\n"
    );

    std::fs::write(&path, "settings = { language = \"en\" }\n").unwrap();
    store
        .save_shortcut(ShortcutAction::Stop, "Alt+KeyS")
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("settings = {"), "{text}");
    let settings = Config::load(&path).unwrap().settings;
    assert_eq!(settings.shortcuts.stop, "Alt+KeyS");
    assert_eq!(settings.language, Lang::En);
}

#[test]
fn a_profile_and_a_setting_recorded_at_once_are_both_kept() {
    // One lock for both ports: a profile switch and `voice.output` at
    // the same time each read, change and write the whole file.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    saved_config(&path);
    let store = ConfigStore::new(&path);
    std::thread::scope(|scope| {
        let store = &store;
        scope.spawn(move || {
            for _ in 0..50 {
                store.save_active(&ModelProfileId::new("light")).unwrap();
            }
        });
        scope.spawn(move || {
            for _ in 0..50 {
                store.save_voice_output(false).unwrap();
            }
        });
    });
    let after = Config::load(&path).unwrap();
    assert_eq!(after.active_profile, Some(ModelProfileId::new("light")));
    assert!(!after.settings.voice_output);
}

#[test]
fn records_the_models_folder_and_the_previous_one_together() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let chosen = temp.path().join("chosen").join("Jarvis").join("models");
    let folder = ModelsFolder::parse(chosen.to_str().unwrap()).unwrap();
    let destination = ModelsPath::parse(chosen.to_str().unwrap()).unwrap();
    let old = temp.path().join("old").join("models");
    let previous = PreviousModelsFolder::parse(old.to_str().unwrap()).unwrap();
    std::fs::write(
        &path,
        "# mine\nautostartAsked = true\n\n[settings]\nlanguage = \"en\"\n",
    )
    .unwrap();
    let store = ConfigStore::new(&path);

    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("# mine\nautostartAsked = true\n"),
        "{text}"
    );
    assert!(text.contains("modelsFolder = "), "{text}");
    assert!(text.contains("previousModelsFolder = "), "{text}");
    let read = Config::load(&path).unwrap();
    assert_eq!(read.models_folder, Some(folder));
    assert_eq!(read.previous_models_folder, vec![previous.clone()]);

    store.clear_previous_models_folder(&previous).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("previousModelsFolder"), "{text}");
    assert!(text.contains("modelsFolder = "), "{text}");
    assert_eq!(Config::load(&path).unwrap().previous_models_folder, []);

    store.save_models_folder(None, &destination, None).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("modelsFolder"), "{text}");
    assert!(
        text.starts_with("# mine\nautostartAsked = true\n"),
        "{text}"
    );
    let read = Config::load(&path).unwrap();
    assert_eq!(read.models_folder, None);
    assert_eq!(read.previous_models_folder, []);
}

#[test]
fn a_move_rewrites_a_custom_model_inside_the_old_folder_in_the_same_write() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let old = temp.path().join("old").join("models");
    let new = temp.path().join("new").join("Jarvis").join("models");
    let previous = PreviousModelsFolder::parse(old.to_str().unwrap()).unwrap();
    let destination = ModelsPath::parse(new.to_str().unwrap()).unwrap();
    let folder = ModelsFolder::parse(new.to_str().unwrap()).unwrap();
    let custom = old.join("mine").join("model.gguf");
    std::fs::write(
        &path,
        format!("# mine\ncustomModel = {:?}\n", custom.to_string_lossy()),
    )
    .unwrap();
    let store = ConfigStore::new(&path);

    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();

    let expected = new
        .join("mine")
        .join("model.gguf")
        .to_string_lossy()
        .into_owned();
    let read = Config::load(&path).unwrap();
    assert_eq!(read.custom_model.as_deref(), Some(expected.as_str()));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# mine\n"), "{text}");

    // A model outside the old folder stays where it is.
    let elsewhere = temp.path().join("elsewhere").join("model.gguf");
    std::fs::write(
        &path,
        format!("customModel = {:?}\n", elsewhere.to_string_lossy()),
    )
    .unwrap();
    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();
    let expected = elsewhere.to_string_lossy().into_owned();
    let read = Config::load(&path).unwrap();
    assert_eq!(read.custom_model.as_deref(), Some(expected.as_str()));
}

#[test]
fn a_stale_cleanup_keeps_the_previous_folder_a_newer_move_recorded() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let old = temp.path().join("old").join("models");
    let newer = temp.path().join("new").join("models");
    let old = PreviousModelsFolder::parse(old.to_str().unwrap()).unwrap();
    let newer = PreviousModelsFolder::parse(newer.to_str().unwrap()).unwrap();
    let destination = ModelsPath::parse(
        temp.path()
            .join("dest")
            .join("Jarvis")
            .join("models")
            .to_str()
            .unwrap(),
    )
    .unwrap();
    let store = ConfigStore::new(&path);
    store
        .save_models_folder(None, &destination, Some(&newer))
        .unwrap();

    store.clear_previous_models_folder(&old).unwrap();
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![newer.clone()]
    );

    store.clear_previous_models_folder(&newer).unwrap();
    assert_eq!(Config::load(&path).unwrap().previous_models_folder, []);
}

#[test]
fn a_second_move_keeps_earlier_previous_folders_until_each_is_cleaned() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let first_path = temp.path().join("a").join("models");
    let second_path = temp.path().join("b").join("Jarvis").join("models");
    let first = PreviousModelsFolder::parse(first_path.to_str().unwrap()).unwrap();
    let second = PreviousModelsFolder::parse(second_path.to_str().unwrap()).unwrap();
    let second_folder = ModelsFolder::parse(second.path().to_str().unwrap()).unwrap();
    let second_dest = ModelsPath::parse(second.path().to_str().unwrap()).unwrap();
    let third_path = temp.path().join("c").join("Jarvis").join("models");
    let third_folder = ModelsFolder::parse(third_path.to_str().unwrap()).unwrap();
    let third_dest = ModelsPath::parse(third_path.to_str().unwrap()).unwrap();
    let store = ConfigStore::new(&path);
    let saved_key = |text: &str| {
        text.parse::<toml::Table>()
            .unwrap()
            .remove("previousModelsFolder")
    };

    // First move: one previous folder is written as a plain string so older
    // versions still start.
    store
        .save_models_folder(Some(&second_folder), &second_dest, Some(&first))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        matches!(saved_key(&text), Some(toml::Value::String(_))),
        "{text}"
    );
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![first.clone()]
    );

    // Second move before the first was cleaned: both stay as a list.
    store
        .save_models_folder(Some(&third_folder), &third_dest, Some(&second))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        matches!(saved_key(&text), Some(toml::Value::Array(_))),
        "{text}"
    );
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![first.clone(), second.clone()]
    );

    // A move with no copy (`previous: None`) keeps the pending list intact.
    let fourth_path = temp.path().join("d").join("Jarvis").join("models");
    let fourth_folder = ModelsFolder::parse(fourth_path.to_str().unwrap()).unwrap();
    let fourth_dest = ModelsPath::parse(fourth_path.to_str().unwrap()).unwrap();
    store
        .save_models_folder(Some(&fourth_folder), &fourth_dest, None)
        .unwrap();
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![first.clone(), second.clone()]
    );

    // Moving back to a folder that was pending removes it from the list.
    store
        .save_models_folder(Some(&second_folder), &second_dest, None)
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        matches!(saved_key(&text), Some(toml::Value::String(_))),
        "{text}"
    );
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![first.clone()]
    );

    // Add `second` back, then clear `first`: `second` stays as a single string.
    store
        .save_models_folder(Some(&third_folder), &third_dest, Some(&second))
        .unwrap();
    store.clear_previous_models_folder(&first).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        matches!(saved_key(&text), Some(toml::Value::String(_))),
        "{text}"
    );
    assert_eq!(
        Config::load(&path).unwrap().previous_models_folder,
        vec![second.clone()]
    );

    store.clear_previous_models_folder(&second).unwrap();
    assert_eq!(Config::load(&path).unwrap().previous_models_folder, []);
}

#[cfg(unix)]
#[test]
fn a_brought_model_through_a_symlink_is_rewritten_on_move() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let real_old = temp.path().join("real").join("Jarvis").join("models");
    std::fs::create_dir_all(real_old.join("mine")).unwrap();
    std::fs::write(real_old.join("mine").join("model.gguf"), b"weights").unwrap();
    let link_root = temp.path().join("link");
    symlink(temp.path().join("real"), &link_root).unwrap();
    let linked_old = link_root.join("Jarvis").join("models");

    let new = temp.path().join("new").join("Jarvis").join("models");
    let folder = ModelsFolder::parse(new.to_str().unwrap()).unwrap();
    let destination = ModelsPath::parse(new.to_str().unwrap()).unwrap();
    let expected = new
        .join("mine")
        .join("model.gguf")
        .to_string_lossy()
        .into_owned();
    let store = ConfigStore::new(&path);

    // `customModel` goes through the link while `previous` is the real path.
    let linked_custom = linked_old.join("mine").join("model.gguf");
    std::fs::write(
        &path,
        format!("customModel = {:?}\n", linked_custom.to_string_lossy()),
    )
    .unwrap();
    let previous = PreviousModelsFolder::parse(real_old.to_str().unwrap()).unwrap();
    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();
    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some(expected.as_str())
    );

    // And the reverse: `previous` goes through the link while `customModel` is
    // the real path.
    let real_custom = real_old.join("mine").join("model.gguf");
    std::fs::write(
        &path,
        format!("customModel = {:?}\n", real_custom.to_string_lossy()),
    )
    .unwrap();
    let linked_previous = PreviousModelsFolder::parse(linked_old.to_str().unwrap()).unwrap();
    store
        .save_models_folder(Some(&folder), &destination, Some(&linked_previous))
        .unwrap();
    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some(expected.as_str())
    );

    // A symlink to a subfolder or directly to the GGUF inside `previous`
    // follows the move too, so cleanup does not break it.
    let sub_link = temp.path().join("linked-sub");
    symlink(real_old.join("mine"), &sub_link).unwrap();
    let sub_custom = sub_link.join("model.gguf");
    std::fs::write(
        &path,
        format!("customModel = {:?}\n", sub_custom.to_string_lossy()),
    )
    .unwrap();
    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();
    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some(expected.as_str())
    );

    let file_link = temp.path().join("linked-model.gguf");
    symlink(&real_custom, &file_link).unwrap();
    std::fs::write(
        &path,
        format!("customModel = {:?}\n", file_link.to_string_lossy()),
    )
    .unwrap();
    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();
    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some(expected.as_str())
    );

    // A symlink inside `previous` pointing to a GGUF outside it stays put.
    let outside = temp.path().join("outside.gguf");
    std::fs::write(&outside, b"outside").unwrap();
    let link_inside = real_old.join("escape.gguf");
    symlink(&outside, &link_inside).unwrap();
    let escape = link_inside.to_string_lossy().into_owned();
    std::fs::write(
        &path,
        format!("customModel = {:?}\n", link_inside.to_string_lossy()),
    )
    .unwrap();
    store
        .save_models_folder(Some(&folder), &destination, Some(&previous))
        .unwrap();
    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some(escape.as_str())
    );
}

#[test]
fn a_delay_at_the_toml_integer_limit_saves_and_one_above_it_fails() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let store = ConfigStore::new(&path);
    let max = jarvis_protocol::Millis::new(i64::MAX.unsigned_abs());
    let at_limit = CoreSettings {
        auto_pause_ms: max,
        ..CoreSettings::default()
    };
    SettingsStore::save_settings(&store, &at_limit).unwrap();
    assert_eq!(Config::load(&path).unwrap().settings.auto_pause_ms, max);

    let above_limit = CoreSettings {
        auto_pause_ms: jarvis_protocol::Millis::new(i64::MAX.unsigned_abs() + 1),
        ..CoreSettings::default()
    };
    assert!(matches!(
        SettingsStore::save_settings(&store, &above_limit),
        Err(StoreError::Write(_))
    ));
}
