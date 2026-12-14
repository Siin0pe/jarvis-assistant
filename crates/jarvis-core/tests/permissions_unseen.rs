//! A call a plugin's window asks runs unseen, outside any turn, only when
//! the gate would neither announce nor ask it: a described tool that only
//! reads, its paths judged as for any call, under the user's mode and
//! rules. Anything else is left to a turn.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use jarvis_protocol::{
    Decision, Engine as _, Lang, PermissionRule, PermissionSettings, PluginId, RequestedAction,
    ToolOutcome, ValidationMode,
};
use serde_json::json;
use support::{ran, settings, setup_with};

/// The files' window asking `tool` on `path`.
fn asked(tool: &str, path: &str) -> RequestedAction {
    RequestedAction {
        plugin_id: PluginId::new("jarvis.files"),
        tool: tool.to_owned(),
        arguments: json!({ "path": path }),
    }
}

/// Whether `tool` on `path` runs unseen under `settings`, and what ran.
async fn unseen(settings: PermissionSettings, tool: &str, path: &str) -> (bool, Vec<String>) {
    let mut s = setup_with(Vec::new(), settings).await;
    let result = s.engine.run_unseen(&asked(tool, path), Lang::Fr).await;
    if let Some(result) = &result {
        assert_eq!(result.outcome, ToolOutcome::Done);
    }
    // Unseen: nothing published, no plan and no card.
    assert!(s.events.try_recv().is_err(), "an event was published");
    (result.is_some(), ran(&s.tools))
}

#[tokio::test]
async fn a_read_runs_unseen_where_the_mode_shows_no_read() {
    for mode in [
        ValidationMode::Off,
        ValidationMode::Sensitive,
        ValidationMode::Actions,
    ] {
        assert_eq!(
            unseen(settings(mode), "files.read", "/home/notes.txt").await,
            (true, vec!["/home/notes.txt".to_owned()]),
            "{mode:?}"
        );
    }
}

#[tokio::test]
async fn the_read_runs_on_the_canonical_path() {
    assert_eq!(
        unseen(
            settings(ValidationMode::Sensitive),
            "files.read",
            "/link/notes.txt"
        )
        .await,
        (true, vec!["/real/notes.txt".to_owned()])
    );
}

#[tokio::test]
async fn a_read_the_gate_would_show_or_refuse_is_left_to_a_turn() {
    let none = (false, Vec::new());
    // Every call asked.
    assert_eq!(
        unseen(
            settings(ValidationMode::All),
            "files.read",
            "/home/notes.txt"
        )
        .await,
        none
    );
    // A protected folder is asked, Jarvis's data refused.
    assert_eq!(
        unseen(
            settings(ValidationMode::Off),
            "files.read",
            "/real/secret/a.txt"
        )
        .await,
        none
    );
    assert_eq!(
        unseen(
            settings(ValidationMode::Off),
            "files.read",
            "/data/jarvis/a.txt"
        )
        .await,
        none
    );
    // The user's « Demander » and « Jamais ».
    for effect in [Decision::Ask, Decision::Deny] {
        let mut asked = settings(ValidationMode::Off);
        asked.rules.push(PermissionRule {
            tool: "files.read".to_owned(),
            argument: None,
            pattern: None,
            effect,
        });
        assert_eq!(
            unseen(asked, "files.read", "/home/notes.txt").await,
            none,
            "{effect:?}"
        );
    }
}

#[tokio::test]
async fn a_change_or_an_undescribed_tool_never_runs_unseen() {
    let none = (false, Vec::new());
    assert_eq!(
        unseen(settings(ValidationMode::Off), "files.delete", "/home/a.txt").await,
        none
    );
    assert_eq!(
        unseen(settings(ValidationMode::Off), "files.wipe", "/home/a.txt").await,
        none
    );
}
