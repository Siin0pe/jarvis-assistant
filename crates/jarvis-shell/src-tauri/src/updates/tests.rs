//! The notes a version leaves for its first start, and the update key.

use jarvis_protocol::UpdateChannel;
use jarvis_protocol::UpdateNotes as _;

use super::{BETA_ENDPOINT, LIVE_ENDPOINT, UpdateNotesFile, endpoints, has_update_key};

fn config(plugins: &serde_json::Value) -> tauri::Config {
    serde_json::from_value(serde_json::json!({
        "identifier": "com.jarvis.test",
        "plugins": plugins,
    }))
    .expect("a configuration")
}

#[test]
fn a_beta_build_follows_the_betas_then_the_stable_releases() {
    // JAR-254: a live build reads only `latest.json`; a beta build reads
    // `latest-beta.json` first, then the stable file, so the stable releases
    // reach it too.
    assert_eq!(endpoints(UpdateChannel::Live), [LIVE_ENDPOINT].as_slice());
    assert_eq!(
        endpoints(UpdateChannel::Beta),
        [BETA_ENDPOINT, LIVE_ENDPOINT].as_slice()
    );
    assert_eq!(
        LIVE_ENDPOINT,
        "https://github.com/Siin0pe/jarvis-assistant/releases/latest/download/latest.json"
    );
    assert_eq!(
        BETA_ENDPOINT,
        "https://github.com/Siin0pe/jarvis-assistant/releases/download/beta/latest-beta.json"
    );
}

#[test]
fn notes_are_shown_once_at_the_start_of_their_version() {
    let dir = tempfile::tempdir().expect("a folder");
    let notes = UpdateNotesFile::new(dir.path().join("update-notes.json"));
    notes.keep("0.1.1", "Les nouveautés").expect("kept");
    assert_eq!(notes.take("0.1.1").as_deref(), Some("Les nouveautés"));
    assert_eq!(notes.take("0.1.1"), None, "taken once");
}

#[test]
fn notes_for_another_version_stay_for_theirs() {
    let dir = tempfile::tempdir().expect("a folder");
    let notes = UpdateNotesFile::new(dir.path().join("update-notes.json"));
    notes.keep("0.1.1", "Les nouveautés").expect("kept");
    assert_eq!(notes.take("0.1.0"), None, "the running version is older");
    assert_eq!(notes.take("0.1.1").as_deref(), Some("Les nouveautés"));
}

#[test]
fn a_missing_or_broken_notes_file_shows_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("update-notes.json");
    let notes = UpdateNotesFile::new(path.clone());
    assert_eq!(notes.take("0.1.1"), None);
    std::fs::write(&path, "not json").expect("written");
    assert_eq!(notes.take("0.1.1"), None);
}

#[test]
fn a_build_has_an_update_key_only_when_the_configuration_carries_one() {
    assert!(!has_update_key(&config(&serde_json::json!({}))));
    assert!(!has_update_key(&config(&serde_json::json!({
        "updater": { "windows": { "installMode": "passive" } }
    }))));
    assert!(!has_update_key(&config(&serde_json::json!({
        "updater": { "pubkey": "  " }
    }))));
    assert!(has_update_key(&config(&serde_json::json!({
        "updater": { "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6" }
    }))));
}
