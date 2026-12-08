//! A rule that could never match is refused when the settings are loaded
//! (JAR-197): written by hand in `permissions.toml`, a `deny` rule kept as
//! it is would forbid nothing, and the user would not know.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::sync::Arc;

use jarvis_core::{EventBus, PermissionGate};
use jarvis_protocol::{Decision, PermissionRule, PermissionSettings, ValidationMode};
use support::{DATA, Paths, Saved, settings};

fn load(argument: Option<&str>, pattern: Option<&str>) -> std::io::Result<PermissionGate> {
    let rule = PermissionRule {
        tool: "files.delete".to_owned(),
        argument: argument.map(str::to_owned),
        pattern: pattern.map(str::to_owned),
        effect: Decision::Deny,
    };
    PermissionGate::new(
        EventBus::new(),
        Arc::new(Paths),
        Arc::new(Saved::default()),
        DATA,
        PermissionSettings {
            rules: vec![rule],
            ..settings(ValidationMode::Sensitive)
        },
    )
}

/// The gate does not start, and says which rule it cannot take.
#[track_caller]
fn refused(argument: Option<&str>, pattern: Option<&str>) {
    let err = load(argument, pattern)
        .map(|_| ())
        .expect_err("a rule that never matches was loaded");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    let said = err.to_string();
    assert!(said.contains("files.delete"), "{err}");
    assert!(
        said.contains(&format!("pattern {:?}", pattern.map(str::to_owned))),
        "{err}"
    );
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
fn a_rule_that_can_match_still_loads() {
    load(Some("/path"), Some("/home/me/**")).unwrap();
    // A whole tool, forbidden.
    load(None, None).unwrap();
}
