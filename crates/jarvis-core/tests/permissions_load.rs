//! A rule that could never match is refused when the settings are loaded:
//! written by hand in `permissions.toml`, a `deny` rule kept as
//! it is would forbid nothing, and the user would not know.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::io;
use std::sync::Arc;

use jarvis_core::{EventBus, OwnFolders, PathResolver, PermissionGate};
use jarvis_protocol::{Decision, Lang, PermissionRule, PermissionSettings};
use support::{DATA, MODELS, Paths, Saved, settings};

/// A rule on the whole `tool`.
fn rule(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        argument: None,
        pattern: None,
        effect,
    }
}

fn load(argument: Option<&str>, pattern: Option<&str>) -> std::io::Result<PermissionGate> {
    load_rule(PermissionRule {
        argument: argument.map(str::to_owned),
        pattern: pattern.map(str::to_owned),
        ..rule("files.delete", Decision::Deny)
    })
}

fn load_rule(rule: PermissionRule) -> std::io::Result<PermissionGate> {
    PermissionGate::new(
        EventBus::new(),
        Arc::new(Paths),
        Arc::new(Saved::default()),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[],
        },
        PermissionSettings {
            rules: vec![rule],
            ..settings()
        },
        Lang::Fr,
    )
}

/// The gate does not start, and names the tool of the rule it cannot take,
/// never what the user wrote in it: this message is logged and shown.
#[track_caller]
fn refused(argument: Option<&str>, pattern: Option<&str>) {
    let err = load(argument, pattern)
        .map(|_| ())
        .expect_err("a rule that never matches was loaded");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    let said = err.to_string();
    assert!(said.contains("files.delete"), "{err}");
    for written in [argument, pattern].into_iter().flatten() {
        assert!(
            written.trim().is_empty() || !said.contains(written),
            "{err}"
        );
    }
}

#[test]
fn a_refusal_never_quotes_the_pattern() {
    let secret = "/home/me/secret-plans";
    for (effect, pattern) in [
        // Refused for its effect, a valid glob.
        (Decision::Ask, secret.to_owned()),
        // Refused by the glob compiler, whose error quotes the glob.
        (Decision::Deny, format!("{secret}/[")),
        (Decision::Allow, format!("{secret}/{{a")),
    ] {
        let err = load_rule(PermissionRule {
            argument: Some("/path".to_owned()),
            pattern: Some(pattern),
            ..rule("files.delete", effect)
        })
        .map(|_| ())
        .expect_err("a rule that cannot be taken was loaded");
        let said = err.to_string();
        assert!(said.contains("files.delete"), "{err}");
        assert!(!said.contains("secret"), "{err}");
    }
}

#[test]
fn an_argument_that_is_not_a_pointer_is_refused() {
    refused(Some("path"), Some("/home/me/**"));
}

#[test]
fn a_pattern_without_an_argument_is_refused() {
    refused(None, Some("/home/me/**"));
}

#[test]
fn an_argument_without_a_pattern_is_refused() {
    refused(Some("/path"), None);
}

#[test]
fn a_blank_pattern_is_refused() {
    refused(Some("/path"), Some(""));
    refused(Some("/path"), Some("  "));
}

#[test]
fn a_rule_naming_no_tool_is_refused() {
    for tool in ["", "  ", " files.delete", "files.delete "] {
        let err = load_rule(rule(tool, Decision::Deny))
            .map(|_| ())
            .expect_err("a rule no call matches was loaded");
        assert!(err.to_string().contains("tool's name"), "{tool:?}: {err}");
    }
}

#[test]
fn an_ask_rule_on_a_value_is_refused_and_one_on_a_whole_tool_loads() {
    let err = load_rule(PermissionRule {
        argument: Some("/path".to_owned()),
        pattern: Some("/home/me/**".to_owned()),
        ..rule("files.delete", Decision::Ask)
    })
    .map(|_| ())
    .expect_err("an ask rule on a value was loaded");
    assert!(err.to_string().contains("covers a whole tool"), "{err}");
    load_rule(rule("files.delete", Decision::Ask)).unwrap();
}

#[test]
fn a_rule_that_can_match_still_loads() {
    load(Some("/path"), Some("/home/me/**")).unwrap();
    // A whole tool, forbidden.
    load(None, None).unwrap();
}

/// Resolves every path but `/nope`, which is gone.
#[derive(Debug)]
struct GoneOnePath;

impl PathResolver for GoneOnePath {
    fn canonicalize(&self, path: &str) -> io::Result<String> {
        if path == "/nope" || path.starts_with("/nope/") {
            return Err(io::Error::new(io::ErrorKind::NotFound, "gone"));
        }
        Ok(path.to_owned())
    }

    fn holds_entries(&self, _canonical: &str) -> io::Result<bool> {
        Ok(false)
    }
}

#[test]
fn a_gate_refuses_to_start_when_a_folder_cannot_be_resolved() {
    let gate = |data_dir: &str, settings: PermissionSettings| {
        PermissionGate::new(
            EventBus::new(),
            Arc::new(GoneOnePath),
            Arc::new(Saved::default()),
            OwnFolders {
                data: data_dir,
                models: MODELS,
                installation: &[],
            },
            settings,
            Lang::Fr,
        )
    };

    // The data folder first, then a protected one: the cause is kept, never
    // turned into "no protected folder".
    let data = gate("/nope", settings()).unwrap_err();
    assert_eq!(data.kind(), io::ErrorKind::NotFound);
    let protected = gate(
        "/data",
        PermissionSettings {
            protected_folders: vec!["/nope".to_owned()],
            ..settings()
        },
    )
    .unwrap_err();
    assert_eq!(protected.kind(), io::ErrorKind::NotFound);
    // An installation folder that cannot be resolved stops the start too: a
    // gate that guards less is not started (ADR-0077).
    let installation = PermissionGate::new(
        EventBus::new(),
        Arc::new(GoneOnePath),
        Arc::new(Saved::default()),
        OwnFolders {
            data: "/data",
            models: MODELS,
            installation: &["/nope"],
        },
        settings(),
        Lang::Fr,
    )
    .unwrap_err();
    assert_eq!(installation.kind(), io::ErrorKind::NotFound);
}

#[test]
fn a_missing_models_folder_does_not_stop_the_gate() {
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(GoneOnePath),
        Arc::new(Saved::default()),
        OwnFolders {
            data: "/data",
            models: "/nope/Jarvis/models",
            installation: &[],
        },
        settings(),
        Lang::Fr,
    );
    assert!(gate.is_ok());
}
