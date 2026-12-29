//! The plugin host through its commands (EF-10, EF-11): enabled and
//! disabled without restart, listed, its choice recorded, the notices of a
//! plugin with the `notify` right shown.

use crate::support::mcp;
use crate::support::plugin_host;

use jarvis_core::ToolExecutor;
use jarvis_protocol::ToolOutcome;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Event, EventEnvelope, Lang, Localized,
    NoticeLevel, PluginId, PluginNotice, PluginNoticeMessage, PluginPermission, PluginState,
    PluginUpcoming, PluginWeather, Sky, Timestamp, ToolCall, ToolCallId, TurnId, UpcomingItem,
    WeatherReading,
};
use serde_json::json;
use tokio::sync::broadcast::Receiver;

use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{WAIT, next, notice_of, plugin, setup, state_of, tool_names};

#[tokio::test]
async fn starts_the_enabled_plugins_only_and_lists_them() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"]), ("files", &["files.list"])]);
    let mut s = setup(
        launcher,
        vec![
            plugin("jarvis.mail", "mail", true, Vec::new()),
            plugin("jarvis.files", "files", false, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Running
    );
    assert_eq!(tool_names(&s.registry).await, ["mail.read"]);
    assert_eq!(s.launcher.starts(), 1);

    let CommandOutcome::Plugins { plugins } = s.host.try_handle(Command::PluginList).await.unwrap()
    else {
        panic!("not a list");
    };
    let states: Vec<(String, PluginState)> = plugins
        .into_iter()
        .map(|info| (info.manifest.plugin.id.to_string(), info.state))
        .collect();
    assert_eq!(
        states,
        [
            ("jarvis.files".to_owned(), PluginState::Disabled),
            ("jarvis.mail".to_owned(), PluginState::Running),
        ]
    );
}

#[tokio::test]
async fn enable_and_disable_without_restart_and_record_the_choice() {
    let launcher = FakeLauncher::with(&[("files", &["files.list"])]);
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.files", "files", false, Vec::new())],
        FakePluginStore::default(),
    );
    s.host.start();
    let files = PluginId::new("jarvis.files");
    let enabled = s
        .host
        .try_handle(Command::PluginEnable {
            plugin_id: files.clone(),
        })
        .await
        .unwrap();
    assert_eq!(enabled, CommandOutcome::Accepted);
    assert_eq!(
        state_of(&mut s.events, "jarvis.files").await,
        PluginState::Starting
    );
    assert_eq!(
        state_of(&mut s.events, "jarvis.files").await,
        PluginState::Running
    );
    assert_eq!(tool_names(&s.registry).await, ["files.list"]);

    // A tool runs on its server.
    let call = ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: files.clone(),
        tool: "files.list".to_owned(),
        arguments: json!({}),
        decision: None,
        summary: None,
        label: None,
    };
    let result = s
        .registry
        .call(
            &TurnId::new("t1"),
            Lang::En,
            &call,
            tokio_util::sync::CancellationToken::new(),
        )
        .await;
    assert_eq!(result.outcome, ToolOutcome::Done);
    assert_eq!(*s.launcher.call_langs.lock(), [Lang::En]);

    let disabled = s
        .host
        .try_handle(Command::PluginDisable {
            plugin_id: files.clone(),
        })
        .await
        .unwrap();
    assert_eq!(disabled, CommandOutcome::Accepted);
    // Gone when the command returns.
    assert_eq!(tool_names(&s.registry).await, Vec::<String>::new());
    assert_eq!(s.launcher.stops(), 1);
    assert_eq!(
        state_of(&mut s.events, "jarvis.files").await,
        PluginState::Disabled
    );
    let result = s
        .registry
        .call(
            &TurnId::new("t2"),
            Lang::Fr,
            &call,
            tokio_util::sync::CancellationToken::new(),
        )
        .await;
    assert_eq!(result.outcome, ToolOutcome::Failed);
    assert_eq!(
        *s.store.saved.lock(),
        [
            ("jarvis.files".to_owned(), true),
            ("jarvis.files".to_owned(), false)
        ]
    );
}

#[tokio::test]
async fn an_unknown_plugin_is_refused() {
    let s = setup(
        FakeLauncher::with(&[]),
        Vec::new(),
        FakePluginStore::default(),
    );
    let outcome = s
        .host
        .try_handle(Command::PluginEnable {
            plugin_id: PluginId::new("jarvis.nope"),
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::UnknownPlugin {
                plugin_id: PluginId::new("jarvis.nope")
            }
        }
    );
    assert_eq!(*s.store.saved.lock(), Vec::<(String, bool)>::new());
    // Not its command: given back.
    assert!(s.host.try_handle(Command::SpeechStop).await.is_err());
}

#[tokio::test]
async fn shows_the_notices_of_a_plugin_with_the_notify_right_only() {
    let launcher = FakeLauncher::with(&[("mail", &[]), ("files", &[])]);
    let mut s = setup(
        launcher,
        vec![
            plugin("jarvis.mail", "mail", true, vec![PluginPermission::Notify]),
            plugin("jarvis.files", "files", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    let sender = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(sender) = s.launcher.notices.lock().clone() {
                return sender;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let say = |text: &str| {
        PluginNoticeMessage::Show(PluginNotice {
            level: NoticeLevel::Info,
            text: Localized::en_fr(text, text),
            spoken: false,
            actions: Vec::new(),
            tag: None,
        })
    };
    sender
        .send((PluginId::new("jarvis.files"), say("from files")))
        .await
        .unwrap();
    sender
        .send((PluginId::new("jarvis.mail"), say("from mail")))
        .await
        .unwrap();
    let notice = notice_of(&mut s.events).await;
    assert_eq!(notice.text, "from mail");
    assert_eq!(notice.plugin_id, Some(PluginId::new("jarvis.mail")));
}

/// The next `upcoming.changed`.
async fn upcoming_of(events: &mut Receiver<EventEnvelope>) -> Option<UpcomingItem> {
    next(events, |event| match event {
        Event::UpcomingChanged { next } => Some(next),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn a_pushed_item_is_published_and_goes_with_its_plugin() {
    let launcher = FakeLauncher::with(&[("reminders", &[])]);
    let mut s = setup(
        launcher,
        vec![plugin(
            "jarvis.reminders",
            "reminders",
            true,
            vec![PluginPermission::Notify],
        )],
        FakePluginStore::default(),
    );
    s.host.start();
    let sender = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(sender) = s.launcher.notices.lock().clone() {
                return sender;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let id = PluginId::new("jarvis.reminders");
    let item = UpcomingItem {
        at_ms: Timestamp::new(10),
        title: "Appeler Alex".to_owned(),
    };
    sender
        .send((
            id.clone(),
            PluginNoticeMessage::Upcoming(PluginUpcoming {
                next: Some(item.clone()),
            }),
        ))
        .await
        .unwrap();
    assert_eq!(upcoming_of(&mut s.events).await, Some(item));
    s.host.disable(&id).await.unwrap();
    assert_eq!(upcoming_of(&mut s.events).await, None);
}

/// The next `weather.changed`.
async fn weather_of(events: &mut Receiver<EventEnvelope>) -> Option<WeatherReading> {
    next(events, |event| match event {
        Event::WeatherChanged { reading } => Some(reading),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn a_pushed_reading_is_published_and_goes_with_its_plugin() {
    let launcher = FakeLauncher::with(&[("weather", &[])]);
    let mut s = setup(
        launcher,
        vec![plugin(
            "jarvis.weather",
            "weather",
            true,
            vec![PluginPermission::Notify],
        )],
        FakePluginStore::default(),
    );
    s.host.start();
    let sender = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(sender) = s.launcher.notices.lock().clone() {
                return sender;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let id = PluginId::new("jarvis.weather");
    let reading = WeatherReading {
        place: "Lyon, France".to_owned(),
        temperature_c: 4,
        sky: Sky::Rain,
        read_at_ms: Timestamp::new(10),
    };
    while state_of(&mut s.events, "jarvis.weather").await != PluginState::Running {}
    sender
        .send((
            id.clone(),
            PluginNoticeMessage::Weather(PluginWeather {
                reading: reading.clone(),
            }),
        ))
        .await
        .unwrap();
    assert_eq!(weather_of(&mut s.events).await, Some(reading));
    s.host.disable(&id).await.unwrap();
    assert_eq!(weather_of(&mut s.events).await, None);
}

#[tokio::test]
async fn a_crashed_plugin_loses_its_item_restarted_or_given_up() {
    let launcher = FakeLauncher::with(&[("reminders", &[])]);
    let mut s = setup(
        launcher,
        vec![plugin(
            "jarvis.reminders",
            "reminders",
            true,
            vec![PluginPermission::Notify],
        )],
        FakePluginStore::default(),
    );
    s.host.start();
    let sender = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(sender) = s.launcher.notices.lock().clone() {
                return sender;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let id = PluginId::new("jarvis.reminders");
    let item = UpcomingItem {
        at_ms: Timestamp::new(10),
        title: "Appeler Alex".to_owned(),
    };
    while state_of(&mut s.events, "jarvis.reminders").await != PluginState::Running {}
    // Three restarts, then given up.
    for attempt in 1..=4 {
        sender
            .send((
                id.clone(),
                PluginNoticeMessage::Upcoming(PluginUpcoming {
                    next: Some(item.clone()),
                }),
            ))
            .await
            .unwrap();
        assert_eq!(upcoming_of(&mut s.events).await, Some(item.clone()));
        s.launcher.crash("reminders", "boom");
        assert_eq!(upcoming_of(&mut s.events).await, None);
        let state = state_of(&mut s.events, "jarvis.reminders").await;
        if attempt <= 3 {
            assert_eq!(state, PluginState::Restarting { attempt });
            assert_eq!(
                state_of(&mut s.events, "jarvis.reminders").await,
                PluginState::Running
            );
        } else {
            assert!(matches!(state, PluginState::Failed { .. }), "{state:?}");
        }
    }
}

#[tokio::test]
async fn a_choice_not_recorded_is_kept_and_told() {
    let launcher = FakeLauncher::with(&[("files", &["files.list"])]);
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.files", "files", false, Vec::new())],
        FakePluginStore {
            fail: true,
            ..FakePluginStore::default()
        },
    );
    s.host.enable(&PluginId::new("jarvis.files")).await.unwrap();
    // The warning, and the plugin running anyway, in either order.
    let (mut warned, mut running) = (None, false);
    while warned.is_none() || !running {
        match next(&mut s.events, Some).await {
            Event::Notice { notice } => warned = Some(notice),
            Event::PluginState { state, .. } => running |= state == PluginState::Running,
            _ => {}
        }
    }
    let notice = warned.unwrap();
    assert_eq!(notice.level, NoticeLevel::Warning);
    assert_eq!(
        notice.text,
        "La fonction files reprendra son ancien réglage au prochain démarrage."
    );
}

#[tokio::test]
async fn a_plugin_notice_follows_a_language_change_on_the_bus() {
    let launcher = FakeLauncher::with(&[("files", &["files.list"])]);
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.files", "files", false, Vec::new())],
        FakePluginStore {
            fail: true,
            ..FakePluginStore::default()
        },
    );
    s.bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    s.host.enable(&PluginId::new("jarvis.files")).await.unwrap();
    let notice = notice_of(&mut s.events).await;
    assert_eq!(notice.level, NoticeLevel::Warning);
    assert_eq!(
        notice.text,
        "The files plugin will go back to its old setting at the next start."
    );
}
