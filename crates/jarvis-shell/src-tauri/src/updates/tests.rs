//! The notes a version leaves for its first start, and the update key.

use jarvis_protocol::UpdateChannel;

use super::{BETA_ENDPOINT, LIVE_ENDPOINT, endpoints, has_update_key};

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
