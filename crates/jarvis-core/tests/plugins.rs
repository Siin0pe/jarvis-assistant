//! The plugin host through its commands (EF-10, EF-11, spec §6.4): enabled
//! and disabled without restart, a crash restarted three times then given
//! up with a notice, the notices of a plugin with the `notify` right shown.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/mcp.rs"]
mod mcp;

use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{AgentLoop, BuiltinPlugin, EventBus, PluginHost, ToolExecutor, ToolRegistry};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Engine, Event, EventEnvelope, Lang, McpServerSpec,
    NoticeLevel, PLUGIN_API, PluginEngineSpec, PluginId, PluginManifest, PluginMeta, PluginNotice,
    PluginNoticeMessage, PluginPermission, PluginState, ToolCall, ToolCallId, TurnId,
};
use serde_json::json;
use tokio::sync::broadcast;

use fakes::{FakeGate, model};
use mcp::{FakeLauncher, FakePluginStore};

const WAIT: Duration = Duration::from_secs(5);

fn plugin(
    id: &str,
    command: &str,
    enabled: bool,
    permissions: Vec<PluginPermission>,
) -> BuiltinPlugin {
    let plugin_id = PluginId::new(id);
    BuiltinPlugin {
        manifest: PluginManifest {
            plugin: PluginMeta {
                id: plugin_id.clone(),
                name: id.trim_start_matches("jarvis.").to_owned(),
                version: "0.1.0".to_owned(),
                api: PLUGIN_API.to_owned(),
                default_enabled: enabled,
                permissions,
            },
            engine: None,
            front: None,
            interface: None,
            settings: Vec::new(),
        },
        engine: Some(PluginEngineSpec {
            plugin_id,
            servers: vec![McpServerSpec {
                name: "main".to_owned(),
                command: command.to_owned(),
                args: Vec::new(),
                env: Vec::new(),
            }],
            skills: Vec::new(),
            tools: Vec::new(),
        }),
        enabled,
    }
}

struct Setup {
    host: PluginHost,
    launcher: Arc<FakeLauncher>,
    registry: Arc<ToolRegistry>,
    store: Arc<FakePluginStore>,
    events: broadcast::Receiver<EventEnvelope>,
}

fn setup(
    launcher: Arc<FakeLauncher>,
    plugins: Vec<BuiltinPlugin>,
    store: FakePluginStore,
) -> Setup {
    let registry = Arc::new(ToolRegistry::new(launcher.clone()));
    let engine: Arc<dyn Engine> = Arc::new(AgentLoop::new(
        model(Vec::new()),
        registry.clone(),
        FakeGate::allowing(),
    ));
    let bus = EventBus::new();
    let events = bus.subscribe();
    let store = Arc::new(store);
    let host = PluginHost::new(
        engine,
        registry.clone(),
        bus,
        store.clone(),
        Lang::Fr,
        plugins,
    );
    Setup {
        host,
        launcher,
        registry,
        store,
        events,
    }
}

/// Waits for the next event `pick` keeps.
async fn next<T>(
    events: &mut broadcast::Receiver<EventEnvelope>,
    mut pick: impl FnMut(Event) -> Option<T>,
) -> T {
    tokio::time::timeout(WAIT, async {
        loop {
            let envelope = events.recv().await.expect("bus closed");
            if let Some(found) = pick(envelope.event) {
                return found;
            }
        }
    })
    .await
    .expect("no such event in time")
}

async fn state_of(events: &mut broadcast::Receiver<EventEnvelope>, id: &str) -> PluginState {
    next(events, |event| match event {
        Event::PluginState { plugin_id, state } if plugin_id.as_str() == id => Some(state),
        _ => None,
    })
    .await
}

async fn tool_names(registry: &ToolRegistry) -> Vec<String> {
    registry
        .tools()
        .await
        .into_iter()
        .map(|tool| tool.spec.name)
        .collect()
}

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
    };
    let result = s
        .registry
        .call(
            &TurnId::new("t1"),
            &call,
            tokio_util::sync::CancellationToken::new(),
        )
        .await;
    assert!(!result.is_error);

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
            &call,
            tokio_util::sync::CancellationToken::new(),
        )
        .await;
    assert!(result.is_error);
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
async fn a_crash_is_restarted_three_times_then_given_up_with_a_notice() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"])]);
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.mail", "mail", true, Vec::new())],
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
    for attempt in 1..=3 {
        s.launcher.crash("mail", "panicked at main.rs");
        assert_eq!(
            state_of(&mut s.events, "jarvis.mail").await,
            PluginState::Restarting { attempt }
        );
        assert_eq!(
            state_of(&mut s.events, "jarvis.mail").await,
            PluginState::Running
        );
    }
    s.launcher.crash("mail", "panicked at main.rs");
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Failed {
            reason: "panicked at main.rs".to_owned()
        }
    );
    let notice = next(&mut s.events, |event| match event {
        Event::Notice { notice } => Some(notice),
        _ => None,
    })
    .await;
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(notice.spoken);
    assert_eq!(
        notice.text,
        "Le plugin mail ne répond plus, je l'ai désactivé."
    );
    assert_eq!(tool_names(&s.registry).await, Vec::<String>::new());
    assert_eq!(s.launcher.starts(), 4);

    // The user starts it again: three restarts anew.
    s.host.enable(&PluginId::new("jarvis.mail")).await.unwrap();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Running
    );
    s.launcher.crash("mail", "again");
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Restarting { attempt: 1 }
    );
}

#[tokio::test]
async fn a_start_that_fails_counts_as_a_crash() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"])]);
    launcher.refuse.lock().insert("mail".to_owned(), 4);
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.mail", "mail", true, Vec::new())],
        FakePluginStore::default(),
    );
    s.host.start();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    for attempt in 1..=3 {
        assert_eq!(
            state_of(&mut s.events, "jarvis.mail").await,
            PluginState::Restarting { attempt }
        );
    }
    let PluginState::Failed { reason } = state_of(&mut s.events, "jarvis.mail").await else {
        panic!("not given up");
    };
    assert!(reason.contains("cannot start: refused"), "{reason}");
    assert_eq!(s.launcher.starts(), 4);
}

#[tokio::test(start_paused = true)]
async fn a_start_that_hangs_is_given_up_after_its_limit() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"])]);
    launcher.hang.lock().push("mail".to_owned());
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.mail", "mail", true, Vec::new())],
        FakePluginStore::default(),
    );
    s.host.start();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    let before = tokio::time::Instant::now();
    // On the paused clock, the helpers' 5 s limit would fire first.
    let restarting = tokio::time::timeout(jarvis_core::PLUGIN_START_LIMIT * 2, async {
        loop {
            if let Event::PluginState { state, .. } = s.events.recv().await.unwrap().event {
                return state;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(restarting, PluginState::Restarting { attempt: 1 });
    assert_eq!(before.elapsed(), jarvis_core::PLUGIN_START_LIMIT);
}

#[tokio::test]
async fn disable_during_a_hanging_start_stops_it() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"])]);
    launcher.hang.lock().push("mail".to_owned());
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.mail", "mail", true, Vec::new())],
        FakePluginStore::default(),
    );
    s.host.start();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    tokio::time::timeout(WAIT, s.host.disable(&PluginId::new("jarvis.mail")))
        .await
        .expect("disable waited for the start")
        .unwrap();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Disabled
    );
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
            text: text.to_owned(),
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
    let notice = next(&mut s.events, |event| match event {
        Event::Notice { notice } => Some(notice),
        _ => None,
    })
    .await;
    assert_eq!(notice.text, "from mail");
    assert_eq!(notice.plugin_id, Some(PluginId::new("jarvis.mail")));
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
        "Je n'ai pas pu enregistrer ce choix pour le plugin files."
    );
}
