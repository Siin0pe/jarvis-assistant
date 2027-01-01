//! A rule that could never match is refused when the settings are loaded:
//! written by hand in `permissions.toml`, a `deny` rule kept as
//! it is would forbid nothing, and the user would not know.

use crate::support::permissions as support;

use std::io;
use std::sync::Arc;

use jarvis_core::{EventBus, OwnFolders, PathLookup, PathResolver, PermissionGate};
use jarvis_protocol::{Decision, PermissionRule, PermissionSettings};
use support::{DATA, MODELS, Paths, Saved, settings, whole};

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
        Arc::new(jarvis_protocol::mock::known_services()),
    )
}

#[test]
fn a_rule_naming_no_tool_is_refused() {
    for tool in ["", "  ", " files.delete", "files.delete "] {
        let err = load_rule(whole(tool, Decision::Deny))
            .map(|_| ())
            .expect_err("a rule no call matches was loaded");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("tool's name"), "{tool:?}: {err}");
    }
    load_rule(whole("files.delete", Decision::Deny)).unwrap();
}

/// Resolves every path but `/nope`, which is gone.
#[derive(Debug)]
struct GoneOnePath;

impl PathResolver for GoneOnePath {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> io::Result<String> {
        if path == "/nope" || path.starts_with("/nope/") {
            return Err(io::Error::new(io::ErrorKind::NotFound, "gone"));
        }
        Ok(path.to_owned())
    }

    fn holds_entries(&self, _path: &str) -> io::Result<bool> {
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
            Arc::new(jarvis_protocol::mock::known_services()),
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
    // gate that guards less is not started (ADR-0240).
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
        Arc::new(jarvis_protocol::mock::known_services()),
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
        Arc::new(jarvis_protocol::mock::known_services()),
    );
    assert!(gate.is_ok());
}
