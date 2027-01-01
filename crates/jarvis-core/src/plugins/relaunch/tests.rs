//! Readiness checks and wait bounds for `plugins.enable` (JAR-415).

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{Localized, PLUGIN_API, PluginId, PluginManifest, PluginMeta, PluginState};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::sync::Notify;

use super::super::builtin::BuiltinPlugin;
use super::super::state::Entry;
use super::{PLUGIN_ENABLE_WAIT, Ready, check_ready, wait_for_ready};

fn entry(id: &str, name: &str, state: PluginState) -> (PluginId, Entry) {
    let plugin_id = PluginId::new(id);
    let plugin = Arc::new(BuiltinPlugin {
        manifest: PluginManifest {
            plugin: PluginMeta {
                id: plugin_id.clone(),
                name: Localized::new(name),
                description: Localized::new(""),
                version: "0.1.0".to_owned(),
                api: PLUGIN_API.to_owned(),
                default_enabled: false,
                permissions: Vec::new(),
                hosts: Vec::new(),
                requires: Vec::new(),
                icon: None,
            },
            engine: None,
            front: None,
            home: None,
            settings: Vec::new(),
            accounts: Vec::new(),
        },
        engine: None,
        enabled: false,
        icon_svg: None,
        team: true,
    });
    let mut item = Entry::new(plugin);
    item.state = state;
    (plugin_id, item)
}

#[test]
fn check_ready_fails_when_a_required_dependency_failed() {
    let study = PluginId::new("jarvis.study");
    let files = PluginId::new("jarvis.files");
    let plugins = BTreeMap::from([
        entry("jarvis.study", "Révisions", PluginState::Running),
        entry(
            "jarvis.files",
            "Fichiers",
            PluginState::Failed {
                reason: "spawn failed".to_owned(),
            },
        ),
    ]);

    assert_eq!(
        check_ready(&plugins, &study, &[files, study.clone()]),
        Ready::Failed("required plugin Fichiers could not start: spawn failed".to_owned())
    );
}

#[test]
fn check_ready_fails_when_a_required_dependency_is_disabled_or_missing() {
    let study = PluginId::new("jarvis.study");
    let files = PluginId::new("jarvis.files");
    let missing = PluginId::new("jarvis.missing");
    let plugins = BTreeMap::from([
        entry("jarvis.study", "Révisions", PluginState::Running),
        entry("jarvis.files", "Fichiers", PluginState::Disabled),
    ]);

    assert_eq!(
        check_ready(&plugins, &study, &[files, study.clone()]),
        Ready::Failed("required plugin Fichiers was turned off before starting".to_owned())
    );
    assert_eq!(
        check_ready(&plugins, &study, &[missing, study.clone()]),
        Ready::Failed("required plugin jarvis.missing is missing".to_owned())
    );
}

#[test]
fn check_ready_waits_while_a_required_dependency_is_starting_then_reports_running() {
    let study = PluginId::new("jarvis.study");
    let files = PluginId::new("jarvis.files");
    let mut plugins = BTreeMap::from([
        entry("jarvis.study", "Révisions", PluginState::Running),
        entry("jarvis.files", "Fichiers", PluginState::Starting),
    ]);

    assert_eq!(
        check_ready(&plugins, &study, &[files.clone(), study.clone()]),
        Ready::Waiting
    );

    plugins.get_mut(&files).unwrap().state = PluginState::Running;
    assert_eq!(
        check_ready(&plugins, &study, &[files, study.clone()]),
        Ready::Running
    );
}

#[tokio::test(start_paused = true)]
async fn wait_for_ready_falls_back_to_still_starting_before_tool_timeout() {
    let files = PluginId::new("jarvis.files");
    let plugins = Mutex::new(BTreeMap::from([entry(
        "jarvis.files",
        "files",
        PluginState::Starting,
    )]));
    let state_changed = Notify::new();
    let started = tokio::time::Instant::now();

    let result = wait_for_ready(
        &plugins,
        &state_changed,
        &files,
        "files",
        std::slice::from_ref(&files),
    )
    .await;

    let elapsed = started.elapsed();
    assert_eq!(
        serde_json::from_str::<Value>(&result.unwrap()).unwrap(),
        json!({ "plugin": "files", "status": "starting", "tools": "with the user's next request" })
    );
    assert_eq!(elapsed, PLUGIN_ENABLE_WAIT);
    assert!(elapsed < crate::agent::TOOL_TIMEOUT);
}

#[tokio::test]
async fn wait_for_ready_wakes_and_reports_a_failed_required_dependency() {
    let study = PluginId::new("jarvis.study");
    let files = PluginId::new("jarvis.files");
    let plugins = Arc::new(Mutex::new(BTreeMap::from([
        entry("jarvis.study", "Révisions", PluginState::Running),
        entry("jarvis.files", "Fichiers", PluginState::Starting),
    ])));
    let state_changed = Arc::new(Notify::new());

    let waiter = tokio::spawn({
        let plugins = Arc::clone(&plugins);
        let state_changed = Arc::clone(&state_changed);
        let required = vec![files.clone(), study.clone()];
        async move { wait_for_ready(&plugins, &state_changed, &study, "Révisions", &required).await }
    });

    tokio::task::yield_now().await;
    plugins.lock().get_mut(&files).unwrap().state = PluginState::Failed {
        reason: "crashed".to_owned(),
    };
    state_changed.notify_waiters();

    let err = waiter.await.unwrap().unwrap_err();
    assert!(
        err.contains("required plugin Fichiers could not start: crashed"),
        "{err}"
    );
}

#[tokio::test]
async fn a_plugin_with_settings_to_fill_in_says_so_at_once() {
    let mail = PluginId::new("jarvis.mail");
    let plugins = Mutex::new(BTreeMap::from([entry(
        "jarvis.mail",
        "Mail",
        PluginState::NeedsSettings,
    )]));

    let told = wait_for_ready(
        &plugins,
        &Notify::new(),
        &mail,
        "Mail",
        std::slice::from_ref(&mail),
    )
    .await
    .expect("the plugin is on");

    assert_eq!(
        serde_json::from_str::<Value>(&told).unwrap(),
        json!({ "plugin": "Mail", "status": "on", "tools": 0, "missing": "settings in Fonctions" })
    );
}
