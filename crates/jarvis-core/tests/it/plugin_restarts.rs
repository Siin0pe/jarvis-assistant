//! A plugin that crashes, or does not start, restarted three times, then
//! given up with a notice (spec §6.4).

use crate::support::mcp;
use crate::support::plugin_host;

use std::sync::atomic::Ordering;

use jarvis_protocol::{Event, NoticeLevel, PluginId, PluginState};

use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{WAIT, next, notice_of, plugin, setup, state_of, tool_names};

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
    let notice = notice_of(&mut s.events).await;
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(!notice.spoken);
    assert_eq!(
        notice.text,
        "La fonction mail ne répond plus, je l'ai coupée."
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
async fn with_the_voice_off_the_give_up_notice_is_only_shown() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"])]);
    launcher.refuse.lock().insert("mail".to_owned(), 4);
    let mut s = setup(
        launcher,
        vec![plugin("jarvis.mail", "mail", true, Vec::new())],
        FakePluginStore::default(),
    );
    s.voice.store(false, Ordering::SeqCst);
    s.host.start();
    let notice = notice_of(&mut s.events).await;
    assert_eq!(notice.level, NoticeLevel::Error);
    assert!(!notice.spoken);
}

#[tokio::test]
async fn a_plugin_task_that_panics_is_given_up() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"])]);
    launcher.panic.lock().push("mail".to_owned());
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
    // Not left `starting` for good.
    assert!(matches!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Failed { .. }
    ));
    assert_eq!(tool_names(&s.registry).await, Vec::<String>::new());
    // The user may start it again.
    s.launcher.panic.lock().clear();
    s.host.enable(&PluginId::new("jarvis.mail")).await.unwrap();
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Starting
    );
    assert_eq!(
        state_of(&mut s.events, "jarvis.mail").await,
        PluginState::Running
    );
}

#[tokio::test]
async fn one_plugin_stuck_at_its_start_does_not_hold_up_the_others() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"]), ("files", &["files.list"])]);
    launcher.hang.lock().push("mail".to_owned());
    let mut s = setup(
        launcher,
        vec![
            plugin("jarvis.mail", "mail", true, Vec::new()),
            plugin("jarvis.files", "files", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );

    s.host.start();

    // `mail` never answers its start, which the 30 s limit owns; `files`
    // runs on its own task all the same.
    assert_eq!(
        state_of(&mut s.events, "jarvis.files").await,
        PluginState::Starting
    );
    assert_eq!(
        state_of(&mut s.events, "jarvis.files").await,
        PluginState::Running
    );
    assert_eq!(tool_names(&s.registry).await, ["files.list"]);
}

#[tokio::test]
async fn shutdown_stops_every_plugin() {
    let launcher = FakeLauncher::with(&[("mail", &["mail.read"]), ("files", &["files.list"])]);
    let mut s = setup(
        launcher,
        vec![
            plugin("jarvis.mail", "mail", true, Vec::new()),
            plugin("jarvis.files", "files", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    for _ in 0..4 {
        next(&mut s.events, |event| match event {
            Event::PluginState { .. } => Some(()),
            _ => None,
        })
        .await;
    }
    tokio::time::timeout(WAIT, s.host.shutdown()).await.unwrap();
    assert_eq!(s.launcher.stops(), 2);
    assert_eq!(tool_names(&s.registry).await, Vec::<String>::new());
    // The choices stay as recorded.
    assert_eq!(*s.store.saved.lock(), Vec::<(String, bool)>::new());
}

#[tokio::test]
async fn a_crashing_plugin_leaves_jarvis_and_another_plugin_running() {
    let launcher = FakeLauncher::with(&[
        ("outlook", &["outlook_list_events"]),
        ("mail", &["mail.read"]),
    ]);
    let mut s = setup(
        launcher,
        vec![
            plugin("jarvis.outlook", "outlook", true, Vec::new()),
            plugin("jarvis.mail", "mail", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    let mut running = std::collections::BTreeSet::new();
    while running.len() < 2 {
        if let Event::PluginState {
            plugin_id,
            state: PluginState::Running,
        } = s.events.recv().await.unwrap().event
        {
            running.insert(plugin_id.as_str().to_owned());
        }
    }
    for attempt in 1..=3 {
        s.launcher.crash("outlook", "panicked at main.rs");
        assert_eq!(
            state_of(&mut s.events, "jarvis.outlook").await,
            PluginState::Restarting { attempt }
        );
        assert_eq!(
            state_of(&mut s.events, "jarvis.outlook").await,
            PluginState::Running
        );
    }
    s.launcher.crash("outlook", "panicked at main.rs");
    assert_eq!(
        state_of(&mut s.events, "jarvis.outlook").await,
        PluginState::Failed {
            reason: "panicked at main.rs".to_owned()
        }
    );
    let states: Vec<(String, PluginState)> = s
        .host
        .list()
        .into_iter()
        .map(|listed| (listed.manifest.plugin.id.as_str().to_owned(), listed.state))
        .collect();
    assert!(
        states.contains(&("jarvis.mail".to_owned(), PluginState::Running)),
        "{states:?}"
    );
    assert!(
        states.iter().any(
            |(id, state)| id == "jarvis.outlook" && matches!(state, PluginState::Failed { .. })
        ),
        "{states:?}"
    );
    assert_eq!(tool_names(&s.registry).await, ["mail.read"]);
}

#[tokio::test]
async fn a_crashing_google_plugin_leaves_jarvis_and_another_plugin_running() {
    let launcher = FakeLauncher::with(&[("google", &["list_events"]), ("mail", &["mail.read"])]);
    let mut s = setup(
        launcher,
        vec![
            plugin("jarvis.google", "google", true, Vec::new()),
            plugin("jarvis.mail", "mail", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    let mut running = std::collections::BTreeSet::new();
    while running.len() < 2 {
        if let Event::PluginState {
            plugin_id,
            state: PluginState::Running,
        } = s.events.recv().await.unwrap().event
        {
            running.insert(plugin_id.as_str().to_owned());
        }
    }
    for attempt in 1..=3 {
        s.launcher.crash("google", "panicked at main.rs");
        assert_eq!(
            state_of(&mut s.events, "jarvis.google").await,
            PluginState::Restarting { attempt }
        );
        assert_eq!(
            state_of(&mut s.events, "jarvis.google").await,
            PluginState::Running
        );
    }
    s.launcher.crash("google", "panicked at main.rs");
    assert_eq!(
        state_of(&mut s.events, "jarvis.google").await,
        PluginState::Failed {
            reason: "panicked at main.rs".to_owned()
        }
    );
    let states: Vec<(String, PluginState)> = s
        .host
        .list()
        .into_iter()
        .map(|listed| (listed.manifest.plugin.id.as_str().to_owned(), listed.state))
        .collect();
    assert!(
        states.contains(&("jarvis.mail".to_owned(), PluginState::Running)),
        "{states:?}"
    );
    assert!(
        states.iter().any(
            |(id, state)| id == "jarvis.google" && matches!(state, PluginState::Failed { .. })
        ),
        "{states:?}"
    );
    assert_eq!(tool_names(&s.registry).await, ["mail.read"]);
}
