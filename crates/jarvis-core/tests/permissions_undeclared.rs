//! A tool its plugin's manifest does not describe never runs: the
//! gate knows neither what it does nor which of its arguments are paths.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::io;
use std::sync::Arc;
use std::time::Duration;

use fakes::{calls, context, run, says, text_of};
use jarvis_core::PathResolver;
use jarvis_protocol::{
    Decision, Engine as _, Event, PermissionRule, PermissionSettings, PluginEngineSpec, PluginId,
};
use support::{Paths, allowing, asking, policies, ran, settings, setup_resolving, setup_with};

/// Runs a turn that calls `files.wipe`: nothing is asked, nothing runs, and
/// the model is told why.
async fn never_runs(settings: PermissionSettings) {
    let mode = settings.rules.clone();
    let mut s = setup_with(
        vec![
            calls(&[("files.wipe", r#"{"path":"/data/jarvis/permissions.toml"}"#)]),
            says(&["ok"]),
        ],
        settings,
    )
    .await;
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("efface", vec![])),
    )
    .await
    .unwrap_or_else(|_| panic!("{mode:?}: a card waits for an answer"));
    while let Ok(envelope) = s.events.try_recv() {
        assert!(
            !matches!(envelope.event, Event::PermissionRequest { .. }),
            "{mode:?}: asked"
        );
    }
    assert_eq!(ran(&s.tools), Vec::<String>::new(), "{mode:?}");
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("manifest"), "{mode:?}: {result}");
}

#[tokio::test]
async fn an_undeclared_tool_never_runs_whatever_its_permission() {
    for settings in [
        settings(),
        allowing(&["files.wipe"]),
        asking(&["files.wipe"]),
    ] {
        never_runs(settings).await;
    }
}

#[tokio::test]
async fn a_rule_that_allows_it_does_not_make_it_run() {
    let allow = PermissionRule {
        tool: "files.wipe".to_owned(),
        argument: None,
        pattern: None,
        effect: Decision::Allow,
    };
    never_runs(PermissionSettings {
        rules: vec![allow],
        ..settings()
    })
    .await;
}

#[tokio::test]
async fn a_tool_taken_off_the_manifest_no_longer_runs() {
    let s = setup_with(
        vec![
            calls(&[("files.delete", r#"{"path":"/a.txt"}"#)]),
            says(&["ok"]),
        ],
        allowing(&["files.delete"]),
    )
    .await;
    // Registered again, `files.delete` gone: its old policy goes with it.
    let mut tools = policies();
    tools.retain(|tool| tool.name != "files.delete");
    s.engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.files"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools,
        })
        .await
        .unwrap();
    run(&s.engine, context("efface", vec![])).await;
    assert_eq!(ran(&s.tools), Vec::<String>::new());
}

/// Resolves like [`Paths`], but panics on a path in `/boom`: a file system
/// that fails in a way the gate did not plan for.
#[derive(Debug)]
struct PanicsInBoom;

impl PathResolver for PanicsInBoom {
    fn canonicalize(&self, path: &str) -> io::Result<String> {
        assert!(!path.starts_with("/boom"), "the resolver broke on {path}");
        Paths.canonicalize(path)
    }

    fn holds_entries(&self, canonical: &str) -> io::Result<bool> {
        Paths.holds_entries(canonical)
    }
}

#[tokio::test]
async fn a_resolver_that_panics_runs_nothing_and_the_model_is_told() {
    // The gate assesses on a blocking thread: a panic there reviews nothing,
    // and a call that was not reviewed never runs, whatever its permission.
    for settings in [
        settings(),
        allowing(&["files.delete"]),
        asking(&["files.delete"]),
    ] {
        let mode = settings.rules.clone();
        let mut s = setup_resolving(
            vec![
                calls(&[("files.delete", r#"{"path":"/boom/a.txt"}"#)]),
                says(&["ok"]),
            ],
            settings,
            Arc::new(PanicsInBoom),
        )
        .await;
        tokio::time::timeout(
            Duration::from_secs(5),
            run(&s.engine, context("efface", vec![])),
        )
        .await
        .unwrap_or_else(|_| panic!("{mode:?}: a card waits for an answer"));
        while let Ok(envelope) = s.events.try_recv() {
            assert!(
                !matches!(envelope.event, Event::PermissionRequest { .. }),
                "{mode:?}: asked"
            );
        }
        assert_eq!(ran(&s.tools), Vec::<String>::new(), "{mode:?}");
        let result = text_of(s.model.requests()[1].messages.last().unwrap());
        assert!(result.contains("not reviewed"), "{mode:?}: {result}");
    }
}
