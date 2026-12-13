//! The plugins a plugin needs (`[plugin] requires`, ADR-0095): turning it on
//! turns them on, turning one of them off turns it off, and a plugin needed
//! and absent, or a cycle, leaves everything off.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/mcp.rs"]
mod mcp;
#[path = "support/plugin_host.rs"]
mod plugin_host;

use std::collections::BTreeSet;

use jarvis_protocol::{Command, CommandError, CommandOutcome, Event, PluginId, PluginState};

use mcp::{FakeLauncher, FakePluginStore};
use plugin_host::{next, plugin, requiring, setup, tool_names};

/// Waits until every plugin of `ids` has published `wanted`.
async fn until_all(
    events: &mut tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    ids: &[&str],
    wanted: &PluginState,
) {
    let mut left: BTreeSet<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    next(events, |event| match event {
        Event::PluginState { plugin_id, state } if &state == wanted => {
            left.remove(plugin_id.as_str());
            left.is_empty().then_some(())
        }
        _ => None,
    })
    .await;
}

fn enable(id: &str) -> Command {
    Command::PluginEnable {
        plugin_id: PluginId::new(id),
    }
}

fn disable(id: &str) -> Command {
    Command::PluginDisable {
        plugin_id: PluginId::new(id),
    }
}

#[tokio::test]
async fn turning_one_on_turns_on_what_it_needs() {
    let launcher = FakeLauncher::with(&[
        ("study", &["study.read_course"]),
        ("office", &["office.list_open"]),
        ("files", &["files.list"]),
    ]);
    let mut s = setup(
        launcher,
        vec![
            requiring(
                plugin("jarvis.study", "study", false, Vec::new()),
                &["jarvis.office"],
            ),
            requiring(
                plugin("jarvis.office", "office", false, Vec::new()),
                &["jarvis.files"],
            ),
            plugin("jarvis.files", "files", false, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    let outcome = s.host.try_handle(enable("jarvis.study")).await.unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    until_all(
        &mut s.events,
        &["jarvis.study", "jarvis.office", "jarvis.files"],
        &PluginState::Running,
    )
    .await;
    assert_eq!(
        tool_names(&s.registry).await,
        ["files.list", "office.list_open", "study.read_course"]
    );
    // Each choice is recorded, the plugins needed first, the one asked for last.
    assert_eq!(
        *s.store.saved.lock(),
        [
            ("jarvis.files".to_owned(), true),
            ("jarvis.office".to_owned(), true),
            ("jarvis.study".to_owned(), true),
        ]
    );
}

#[tokio::test]
async fn a_plugin_already_on_is_not_started_again() {
    let launcher = FakeLauncher::with(&[
        ("study", &["study.read_course"]),
        ("office", &["office.list_open"]),
    ]);
    let mut s = setup(
        launcher,
        vec![
            requiring(
                plugin("jarvis.study", "study", false, Vec::new()),
                &["jarvis.office"],
            ),
            plugin("jarvis.office", "office", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    until_all(&mut s.events, &["jarvis.office"], &PluginState::Running).await;
    s.host.try_handle(enable("jarvis.study")).await.unwrap();
    until_all(&mut s.events, &["jarvis.study"], &PluginState::Running).await;
    assert_eq!(s.launcher.starts(), 2);
    assert_eq!(*s.store.saved.lock(), [("jarvis.study".to_owned(), true)]);
}

#[tokio::test]
async fn turning_one_off_turns_off_what_needs_it() {
    let launcher = FakeLauncher::with(&[
        ("study", &["study.read_course"]),
        ("office", &["office.list_open"]),
        ("mail", &["mail.list"]),
    ]);
    let mut s = setup(
        launcher,
        vec![
            requiring(
                plugin("jarvis.study", "study", true, Vec::new()),
                &["jarvis.office"],
            ),
            plugin("jarvis.office", "office", true, Vec::new()),
            plugin("jarvis.mail", "mail", true, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    until_all(
        &mut s.events,
        &["jarvis.study", "jarvis.office", "jarvis.mail"],
        &PluginState::Running,
    )
    .await;
    let outcome = s.host.try_handle(disable("jarvis.office")).await.unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    // Gone when the command returns; the plugin nothing needs stays.
    assert_eq!(tool_names(&s.registry).await, ["mail.list"]);
    assert_eq!(s.launcher.stops(), 2);
    assert_eq!(
        *s.store.saved.lock(),
        [
            ("jarvis.study".to_owned(), false),
            ("jarvis.office".to_owned(), false),
        ]
    );
}

#[tokio::test]
async fn a_plugin_needed_and_absent_leaves_everything_off() {
    let launcher = FakeLauncher::with(&[
        ("study", &["study.read_course"]),
        ("office", &["office.list_open"]),
    ]);
    let s = setup(
        launcher,
        vec![
            requiring(
                plugin("jarvis.study", "study", false, Vec::new()),
                &["jarvis.office"],
            ),
            requiring(
                plugin("jarvis.office", "office", false, Vec::new()),
                &["jarvis.files"],
            ),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    let outcome = s.host.try_handle(enable("jarvis.study")).await.unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::PluginRequirementMissing {
                plugin_id: PluginId::new("jarvis.office"),
                requires: PluginId::new("jarvis.files"),
            }
        }
    );
    assert_eq!(s.launcher.starts(), 0);
    assert_eq!(*s.store.saved.lock(), Vec::<(String, bool)>::new());
}

#[tokio::test]
async fn a_cycle_is_refused_and_starts_nothing() {
    let launcher = FakeLauncher::with(&[("a", &["a.do"]), ("b", &["b.do"])]);
    let s = setup(
        launcher,
        vec![
            requiring(plugin("jarvis.a", "a", true, Vec::new()), &["jarvis.b"]),
            requiring(plugin("jarvis.b", "b", false, Vec::new()), &["jarvis.a"]),
        ],
        FakePluginStore::default(),
    );
    // At start, a plugin on whose needs loop is left off.
    s.host.start();
    let outcome = s.host.try_handle(enable("jarvis.b")).await.unwrap();
    assert!(matches!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::PluginRequirementCycle { .. }
        }
    ));
    assert_eq!(s.launcher.starts(), 0);
    assert_eq!(*s.store.saved.lock(), Vec::<(String, bool)>::new());
}

#[tokio::test]
async fn at_start_a_plugin_on_starts_what_it_needs() {
    let launcher = FakeLauncher::with(&[
        ("study", &["study.read_course"]),
        ("office", &["office.list_open"]),
    ]);
    let mut s = setup(
        launcher,
        vec![
            requiring(
                plugin("jarvis.study", "study", true, Vec::new()),
                &["jarvis.office"],
            ),
            plugin("jarvis.office", "office", false, Vec::new()),
        ],
        FakePluginStore::default(),
    );
    s.host.start();
    until_all(
        &mut s.events,
        &["jarvis.study", "jarvis.office"],
        &PluginState::Running,
    )
    .await;
    assert_eq!(
        tool_names(&s.registry).await,
        ["office.list_open", "study.read_course"]
    );
}
