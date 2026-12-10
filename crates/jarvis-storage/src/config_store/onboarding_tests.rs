//! The first-launch journey's key in `config.toml` (JAR-261, ADR-0072): one
//! key, written alone, read back; a value that cannot be read stops the
//! start and names the key.

use std::fs;

use jarvis_protocol::{OnboardingProgress, OnboardingStep, SettingsStore};

use super::*;
use crate::StorageError;

fn write(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, text).unwrap();
    (temp, path)
}

#[test]
fn a_file_with_no_key_is_a_journey_never_started() {
    let (_temp, path) = write("[settings]\nlanguage = \"en\"\n");
    assert_eq!(Config::load(&path).unwrap().onboarding, None);
    let missing = path.with_file_name("none.toml");
    assert_eq!(Config::load(&missing).unwrap().onboarding, None);
}

#[test]
fn a_step_and_done_are_recorded_under_the_one_key_and_read_back() {
    let (_temp, path) = write("# mine\nautostartAsked = true\n[settings]\nlanguage = \"en\"\n");
    let store = ConfigStore::new(&path);

    store
        .save_onboarding(OnboardingProgress::Step(OnboardingStep::Microphone))
        .unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("onboarding = \"microphone\""), "{text}");
    assert_eq!(
        Config::load(&path).unwrap().onboarding,
        Some(OnboardingProgress::Step(OnboardingStep::Microphone))
    );

    store.save_onboarding(OnboardingProgress::Done).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("onboarding").count(), 1, "{text}");
    assert!(text.contains("onboarding = \"done\""), "{text}");
    assert_eq!(
        Config::load(&path).unwrap().onboarding,
        Some(OnboardingProgress::Done)
    );
}

#[test]
fn a_record_keeps_the_comments_and_every_other_key() {
    let original = "# my own notes\nautostartAsked = true\n\n[settings]\nlanguage = \"en\"\n";
    let (_temp, path) = write(original);

    ConfigStore::new(&path)
        .save_onboarding(OnboardingProgress::Step(OnboardingStep::Model))
        .unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with("# my own notes\nautostartAsked = true\n"),
        "{text}"
    );
    assert!(text.contains("[settings]\nlanguage = \"en\"\n"), "{text}");
    let config = Config::load(&path).unwrap();
    assert!(config.autostart_asked);
    assert_eq!(config.settings.language, jarvis_protocol::Lang::En);
}

#[test]
fn a_record_in_a_missing_file_creates_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");

    ConfigStore::new(&path)
        .save_onboarding(OnboardingProgress::Step(OnboardingStep::Machine))
        .unwrap();

    assert_eq!(
        Config::load(&path).unwrap().onboarding,
        Some(OnboardingProgress::Step(OnboardingStep::Machine))
    );
}

#[test]
fn a_value_that_is_not_a_step_nor_done_is_an_error_that_names_the_key() {
    for bad in [
        "\"finished\"",
        "\"Done\"",
        "\"\"",
        "7",
        "true",
        "[\"done\"]",
    ] {
        let (_temp, path) = write(&format!("onboarding = {bad}\n"));

        // The log's message never quotes the file (JAR-217); the details the
        // user reads do, and name the key.
        let error = Config::load(&path).unwrap_err();
        let StorageError::TomlRead { details, .. } = error else {
            panic!("{bad}: {error:?}");
        };
        assert!(
            details.to_string().contains("onboarding"),
            "{bad}: {details}"
        );
    }
}

#[test]
fn a_record_refuses_a_file_that_does_not_parse_and_leaves_it_alone() {
    let (_temp, path) = write("onboarding = \"nope\"\n");

    let result = ConfigStore::new(&path).save_onboarding(OnboardingProgress::Done);

    assert!(result.is_err());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "onboarding = \"nope\"\n"
    );
}
