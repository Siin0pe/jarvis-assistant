//! The addresses a check asks, what it answers, and the update key.

use jarvis_protocol::UpdateChannel;

use tauri_plugin_updater::Error;

use super::{BETA_ENDPOINT, LIVE_ENDPOINT, answer, endpoints, has_update_key};

fn config(plugins: &serde_json::Value) -> tauri::Config {
    serde_json::from_value(serde_json::json!({
        "identifier": "com.jarvis.test",
        "plugins": plugins,
    }))
    .expect("a configuration")
}

#[test]
fn a_beta_build_follows_the_betas_then_the_stable_releases() {
    // A live build reads only `latest.json`; a beta build reads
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

#[test]
fn an_address_that_failed_is_never_up_to_date() {
    let nothing = || Err::<Option<u8>, _>(Error::ReleaseNotFound);
    let broken = || Err::<Option<u8>, _>(Error::EmptyEndpoints);
    let current = || Ok::<Option<u8>, Error>(None);

    // The channel's own address, whatever its failure.
    assert!(matches!(
        answer(vec![nothing()]),
        Err(Error::ReleaseNotFound)
    ));
    assert!(matches!(
        answer(vec![nothing(), current()]),
        Err(Error::ReleaseNotFound)
    ));
    assert!(matches!(
        answer(vec![broken(), nothing()]),
        Err(Error::EmptyEndpoints)
    ));
    // A fallback that failed, but not one with nothing published.
    assert!(matches!(
        answer(vec![current(), broken()]),
        Err(Error::EmptyEndpoints)
    ));
    assert!(matches!(answer(vec![current(), nothing()]), Ok(None)));
    assert!(matches!(answer(vec![current(), current()]), Ok(None)));
    // An update found wins over any failure.
    assert!(matches!(answer(vec![broken(), Ok(Some(2))]), Ok(Some(2))));
}
