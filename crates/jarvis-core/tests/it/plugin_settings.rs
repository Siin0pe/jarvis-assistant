//! A plugin's own settings through the host's commands: read for its
//! settings screen without a secret's value, checked against its manifest,
//! recorded, given to its servers as `JARVIS_SETTING_<KEY>` at each start,
//! and a running plugin restarted on a change.

use crate::support::mcp;
use crate::support::plugin_host;

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use jarvis_core::BuiltinPlugin;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Localized, PluginId, PluginState, SettingDecl,
    SettingKind, SettingValue,
};

use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{plugin, setup, state_of};

const AGENDA: &str = "jarvis.agenda";

fn decl(key: &str, kind: SettingKind, default: Option<SettingValue>) -> SettingDecl {
    SettingDecl {
        key: key.to_owned(),
        label: Localized::en_fr(key, key),
        kind,
        options: Vec::new(),
        default,
        required: false,
    }
}

/// The agenda with a server URL, a password and a lead time.
fn agenda(enabled: bool) -> BuiltinPlugin {
    let mut agenda = plugin(AGENDA, "agenda", enabled, Vec::new());
    agenda.manifest.settings = vec![
        decl("caldav-url", SettingKind::Text, None),
        decl("caldav-password", SettingKind::Secret, None),
        decl(
            "lead_minutes",
            SettingKind::Number,
            Some(SettingValue::Number(15)),
        ),
    ];
    agenda
}

fn text(value: &str) -> SettingValue {
    SettingValue::Text(value.to_owned())
}

fn configure(values: &[(&str, Option<SettingValue>)]) -> Command {
    Command::PluginConfigure {
        plugin_id: PluginId::new(AGENDA),
        values: values
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    }
}

#[tokio::test]
async fn the_settings_screen_names_a_secret_without_its_value() {
    let store = FakePluginStore::default();
    store.secrets.lock().insert(
        (AGENDA.to_owned(), "caldav-password".to_owned()),
        SettingValue::Text("hunter2".to_owned()),
    );
    store.values.lock().insert(
        (AGENDA.to_owned(), "caldav-url".to_owned()),
        SettingValue::Text("https://dav.example/cal/".to_owned()),
    );
    let s = setup(FakeLauncher::with(&[]), vec![agenda(false)], store);

    let outcome = s
        .host
        .try_handle(Command::PluginSettings {
            plugin_id: PluginId::new(AGENDA),
        })
        .await
        .expect("the host's command");

    let CommandOutcome::PluginSettings {
        values,
        secrets_set,
    } = outcome
    else {
        panic!("not the settings: {outcome:?}");
    };
    assert_eq!(
        values,
        BTreeMap::from([
            (
                "caldav-url".to_owned(),
                SettingValue::Text("https://dav.example/cal/".to_owned())
            ),
            ("lead_minutes".to_owned(), SettingValue::Number(15)),
        ])
    );
    assert_eq!(secrets_set, ["caldav-password"]);
    assert_eq!(s.store.secret_reads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_change_is_recorded_and_restarts_the_running_plugin_with_it() {
    let launcher = FakeLauncher::with(&[("agenda", &["agenda.list"])]);
    let mut s = setup(launcher, vec![agenda(true)], FakePluginStore::default());
    s.host.start();
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Starting);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Running);
    assert_eq!(
        *s.launcher.env.lock(),
        [("JARVIS_SETTING_LEAD_MINUTES".to_owned(), "15".to_owned())]
    );

    let outcome = s
        .host
        .try_handle(configure(&[
            ("caldav-url", Some(text("https://dav.example/cal/"))),
            ("caldav-password", Some(text("hunter2"))),
        ]))
        .await
        .expect("the host's command");

    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Starting);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Running);
    assert_eq!(s.launcher.starts(), 2);
    assert_eq!(s.launcher.stops(), 1);
    let mut env = s.launcher.env.lock().clone();
    env.sort();
    assert_eq!(
        env,
        [
            (
                "JARVIS_SETTING_CALDAV_PASSWORD".to_owned(),
                "hunter2".to_owned()
            ),
            (
                "JARVIS_SETTING_CALDAV_URL".to_owned(),
                "https://dav.example/cal/".to_owned()
            ),
            ("JARVIS_SETTING_LEAD_MINUTES".to_owned(), "15".to_owned()),
        ]
    );
    assert!(
        s.store
            .secrets
            .lock()
            .contains_key(&(AGENDA.to_owned(), "caldav-password".to_owned())),
        "a secret goes to the credential store"
    );
    assert!(
        !s.store
            .values
            .lock()
            .contains_key(&(AGENDA.to_owned(), "caldav-password".to_owned())),
        "a secret never goes to the file"
    );
}

#[tokio::test]
async fn a_plugin_turned_off_keeps_its_change_without_starting() {
    let s = setup(
        FakeLauncher::with(&[("agenda", &[])]),
        vec![agenda(false)],
        FakePluginStore::default(),
    );
    s.host.start();

    let outcome = s
        .host
        .try_handle(configure(&[(
            "lead_minutes",
            Some(SettingValue::Number(5)),
        )]))
        .await
        .expect("the host's command");

    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(s.launcher.starts(), 0);
    assert_eq!(
        s.store
            .values
            .lock()
            .get(&(AGENDA.to_owned(), "lead_minutes".to_owned())),
        Some(&SettingValue::Number(5))
    );
}

#[tokio::test]
async fn a_value_that_does_not_fit_is_refused_and_nothing_is_recorded() {
    let s = setup(
        FakeLauncher::with(&[]),
        vec![agenda(false)],
        FakePluginStore::default(),
    );

    for values in [
        vec![
            ("caldav-url", Some(text("https://dav.example/"))),
            ("lead_minutes", Some(text("soon"))),
        ],
        vec![("unknown", Some(text("x")))],
        vec![("caldav-password", Some(text("")))],
    ] {
        let outcome = s
            .host
            .try_handle(configure(&values))
            .await
            .expect("the host's command");
        assert!(
            matches!(
                outcome,
                CommandOutcome::Rejected {
                    error: CommandError::InvalidArgument { .. }
                }
            ),
            "{outcome:?}"
        );
    }
    assert!(s.store.values.lock().is_empty());
    assert!(s.store.secrets.lock().is_empty());
}

#[tokio::test]
async fn settings_that_cannot_be_read_keep_the_plugin_from_starting() {
    let launcher = FakeLauncher::with(&[("agenda", &["agenda.list"])]);
    let store = FakePluginStore {
        unreadable: true,
        ..FakePluginStore::default()
    };
    let mut s = setup(launcher, vec![agenda(true)], store);
    s.host.start();

    loop {
        match state_of(&mut s.events, AGENDA).await {
            PluginState::Failed { reason } => {
                assert!(reason.contains("settings"), "{reason}");
                break;
            }
            PluginState::Running => panic!("started without its settings"),
            _ => {}
        }
    }
    assert_eq!(s.launcher.starts(), 0);
}

#[tokio::test]
async fn an_unknown_plugin_has_no_settings() {
    let s = setup(
        FakeLauncher::with(&[]),
        Vec::new(),
        FakePluginStore::default(),
    );
    let outcome = s
        .host
        .try_handle(Command::PluginSettings {
            plugin_id: PluginId::new(AGENDA),
        })
        .await
        .expect("the host's command");
    assert!(matches!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::UnknownPlugin { .. }
        }
    ));
}

#[tokio::test]
async fn a_plugin_without_its_required_settings_starts_only_once_they_are_filled() {
    let launcher = FakeLauncher::with(&[("agenda", &["agenda.list"])]);
    let mut needy = agenda(true);
    for decl in &mut needy.manifest.settings {
        decl.required = decl.key.starts_with("caldav");
    }
    let mut s = setup(launcher, vec![needy], FakePluginStore::default());
    s.host.start();
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Starting);
    assert_eq!(
        state_of(&mut s.events, AGENDA).await,
        PluginState::NeedsSettings
    );

    // One of the two is not enough.
    let one = configure(&[("caldav-url", Some(text("https://dav.example/cal/")))]);
    let outcome = s.host.try_handle(one).await.expect("the host's command");
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Starting);
    assert_eq!(
        state_of(&mut s.events, AGENDA).await,
        PluginState::NeedsSettings
    );
    assert_eq!(s.launcher.starts(), 0, "launched without a setting");

    let both = configure(&[("caldav-password", Some(text("hunter2")))]);
    let outcome = s.host.try_handle(both).await.expect("the host's command");
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Starting);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Running);
    assert_eq!(s.launcher.starts(), 1);

    // It can be turned off while it waits, as any plugin.
    let emptied = configure(&[("caldav-url", None)]);
    let outcome = s
        .host
        .try_handle(emptied)
        .await
        .expect("the host's command");
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Starting);
    assert_eq!(
        state_of(&mut s.events, AGENDA).await,
        PluginState::NeedsSettings
    );
    s.host
        .disable(&PluginId::new(AGENDA))
        .await
        .expect("a known plugin");
    assert_eq!(state_of(&mut s.events, AGENDA).await, PluginState::Disabled);
}
