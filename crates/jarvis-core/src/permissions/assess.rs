//! One tool call, assessed alone (spec §6.6): its paths canonicalized and
//! checked against the protected folders (rule 1), the rules applied, and
//! whether the user validates it, given the validation mode (rule 2,
//! ADR-0010). Nothing here waits or publishes.

use std::path::{Path, PathBuf};

use jarvis_protocol::{
    CORE_PLUGIN, Decision, PermissionReason, PlannedCall, ToolCall, ToolPolicy, ValidationMode,
};
use serde_json::Value;
use unicase::UniCase;

use super::ports::PathResolver;
use super::rules::Rules;

/// A call assessed: what the plan shows of it, or why it is refused.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Assessed {
    /// It may run, after the user's validation when `needs_validation`.
    Planned(PlannedCall),
    /// It never runs: a protected folder, a rule, a bad path.
    Refused {
        /// The call, as the model sent it.
        call: ToolCall,
        /// Why, for the model.
        reason: String,
    },
}

/// The policy of the core's own tools: they only read or show.
pub(super) fn core_policy(tool: &str) -> ToolPolicy {
    ToolPolicy {
        name: tool.to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: true,
        summary: None,
        paths: Vec::new(),
    }
}

/// The policy of a plugin tool its manifest does not describe: it may change
/// something, and has no reason to confirm.
pub(super) fn unknown_policy(tool: &str) -> ToolPolicy {
    ToolPolicy {
        read_only: false,
        ..core_policy(tool)
    }
}

/// Assesses `call` under `policy`, the validation `mode` and the `rules`.
/// `protected` holds the canonical protected folders. Blocking: it resolves
/// paths on the file system.
pub(super) fn assess(
    mut call: ToolCall,
    policy: &ToolPolicy,
    mode: ValidationMode,
    rules: &Rules,
    protected: &[PathBuf],
    resolver: &dyn PathResolver,
) -> Assessed {
    // Rule 1, on the canonical paths, which are also what the tool gets.
    let mut canonical_paths = Vec::with_capacity(policy.paths.len());
    for pointer in &policy.paths {
        // A path the gate did not see is never allowed: a tool could fall
        // back on a folder of its own choice, protected or not.
        let Some(value) = call.arguments.pointer(pointer) else {
            return refused(call, format!("the path argument {pointer} is missing"));
        };
        let Some(path) = value.as_str() else {
            return refused(call, format!("the argument {pointer} is not a path"));
        };
        let canonical = match resolver.canonicalize(path) {
            Ok(canonical) => canonical,
            Err(err) => {
                let reason = format!("cannot resolve the path {path:?}: {err}");
                return refused(call, reason);
            }
        };
        if protected
            .iter()
            .any(|folder| within(Path::new(&canonical), folder))
        {
            return refused(call, format!("{canonical} is in a protected folder"));
        }
        canonical_paths.push((pointer, canonical));
    }
    for (pointer, canonical) in canonical_paths {
        if let Some(value) = call.arguments.pointer_mut(pointer) {
            *value = Value::String(canonical);
        }
    }

    let effect = rules.effect(&call, policy);
    if effect == Some(Decision::Deny) {
        return refused(call, "a permission rule refuses it".to_owned());
    }
    let reason = confirm_reason(&call, policy);
    let needs_validation = effect != Some(Decision::Allow)
        && match mode {
            ValidationMode::Off => false,
            ValidationMode::Sensitive => reason.is_some(),
            ValidationMode::Actions => reason.is_some() || !policy.read_only,
            ValidationMode::All => true,
        };
    let summary = policy.summary.as_deref().map_or_else(
        || call.tool.clone(),
        |template| fill(template, &call.arguments),
    );
    call.summary = Some(summary.clone());
    call.decision = Some(if needs_validation {
        Decision::Ask
    } else {
        Decision::Allow
    });
    Assessed::Planned(PlannedCall {
        call,
        summary,
        read_only: policy.read_only,
        reason,
        needs_validation,
    })
}

/// Whether `path` is `folder` or inside it, case ignored (Unicode case
/// folding). Windows and macOS ignore case, and a resolver may keep the case
/// it was given for a path to create (`soft-canonicalize` does for
/// `C:\WINDOWS\new.txt`, JAR-8): comparing case-sensitively let `.SSH`
/// escape `.ssh`. On a system that does not ignore case, this protects a
/// little more, never less.
fn within(path: &Path, folder: &Path) -> bool {
    let mut components = path.components();
    folder.components().all(|expected| {
        components.next().is_some_and(|component| {
            UniCase::new(component.as_os_str().to_string_lossy())
                == UniCase::new(expected.as_os_str().to_string_lossy())
        })
    })
}

fn refused(mut call: ToolCall, reason: String) -> Assessed {
    call.decision = Some(Decision::Deny);
    Assessed::Refused { call, reason }
}

/// The tool's reason to confirm, when its `confirmWhen` argument, if it has
/// one, is present and not empty (an event with attendees invites people).
fn confirm_reason(call: &ToolCall, policy: &ToolPolicy) -> Option<PermissionReason> {
    let reason = policy.confirm?;
    let Some(pointer) = &policy.confirm_when else {
        return Some(reason);
    };
    let present = match call.arguments.pointer(pointer) {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
        Some(_) => true,
    };
    present.then_some(reason)
}

/// `template` with each `{/pointer}` replaced by that argument: a string as
/// it is, any other value as JSON, a missing one as nothing.
fn fill(template: &str, arguments: &Value) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|close| open + close) else {
            break;
        };
        filled.push_str(&rest[..open]);
        let pointer = &rest[open + 1..close];
        match arguments.pointer(pointer) {
            Some(Value::String(text)) => filled.push_str(text),
            Some(other) => filled.push_str(&other.to_string()),
            None => {}
        }
        rest = &rest[close + 1..];
    }
    filled.push_str(rest);
    filled
}

/// Whether `call` is one of the core's own tools.
pub(super) fn is_core(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN
}

#[cfg(test)]
mod tests {
    use std::io;

    use jarvis_protocol::{PermissionRule, PluginId, ToolCallId};
    use serde_json::json;

    use super::*;

    /// Resolves a path to itself, after the folder `/real` stands in for
    /// the link `/link`; refuses a relative path.
    #[derive(Debug)]
    struct Paths;

    impl PathResolver for Paths {
        fn canonicalize(&self, path: &str) -> io::Result<String> {
            if !path.starts_with('/') {
                return Err(io::Error::other("relative path"));
            }
            Ok(path.replacen("/link", "/real", 1).replace("/./", "/"))
        }
    }

    fn settings(validation: ValidationMode, rules: &[PermissionRule]) -> (ValidationMode, Rules) {
        (validation, Rules::compile(rules).unwrap())
    }

    fn assess_in(
        call: ToolCall,
        policy: &ToolPolicy,
        settings: &(ValidationMode, Rules),
        protected: &[PathBuf],
        resolver: &dyn PathResolver,
    ) -> Assessed {
        assess(call, policy, settings.0, &settings.1, protected, resolver)
    }

    fn delete(path: &str) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.files"),
            tool: "files.delete".to_owned(),
            arguments: json!({ "path": path }),
            decision: None,
            summary: None,
        }
    }

    fn delete_policy() -> ToolPolicy {
        ToolPolicy {
            name: "files.delete".to_owned(),
            confirm: Some(PermissionReason::DeleteFile),
            confirm_when: None,
            read_only: false,
            summary: Some("Supprimer {/path}".to_owned()),
            paths: vec!["/path".to_owned()],
        }
    }

    fn planned(assessed: Assessed) -> PlannedCall {
        match assessed {
            Assessed::Planned(planned) => planned,
            Assessed::Refused { reason, .. } => panic!("refused: {reason}"),
        }
    }

    #[test]
    fn a_link_into_a_protected_folder_is_refused() {
        let protected = [PathBuf::from("/real/secret")];
        let assessed = assess_in(
            delete("/link/secret/key"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[]),
            &protected,
            &Paths,
        );
        assert!(
            matches!(&assessed, Assessed::Refused { reason, .. } if reason.contains("protected")),
            "{assessed:?}"
        );
        // A sibling folder with the same prefix is not inside.
        let sibling = assess_in(
            delete("/real/secrets-not/key"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[]),
            &protected,
            &Paths,
        );
        assert!(matches!(sibling, Assessed::Planned(_)), "{sibling:?}");
    }

    #[test]
    fn a_protected_folder_is_matched_whatever_the_case() {
        // A resolver may keep the given case for a path to create, and
        // Windows and macOS ignore it: `/REAL/Secret` is `/real/secret`.
        let protected = [PathBuf::from("/real/secret")];
        let assessed = assess_in(
            delete("/REAL/Secret/new.txt"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[]),
            &protected,
            &Paths,
        );
        assert!(
            matches!(&assessed, Assessed::Refused { reason, .. } if reason.contains("protected")),
            "{assessed:?}"
        );
    }

    #[test]
    fn the_tool_gets_the_canonical_path_that_was_checked() {
        let planned = planned(assess_in(
            delete("/link/./a.txt"),
            &delete_policy(),
            &settings(ValidationMode::Sensitive, &[]),
            &[],
            &Paths,
        ));
        assert_eq!(planned.call.arguments, json!({ "path": "/real/a.txt" }));
        assert_eq!(planned.summary, "Supprimer /real/a.txt");
        assert_eq!(planned.reason, Some(PermissionReason::DeleteFile));
        assert!(planned.needs_validation);
        assert_eq!(planned.call.decision, Some(Decision::Ask));
    }

    #[test]
    fn a_path_that_cannot_be_resolved_is_refused() {
        let assessed = assess_in(
            delete("relative.txt"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[]),
            &[],
            &Paths,
        );
        assert!(matches!(assessed, Assessed::Refused { .. }), "{assessed:?}");
        let not_a_string = assess_in(
            ToolCall {
                arguments: json!({ "path": 3 }),
                ..delete("/x")
            },
            &delete_policy(),
            &settings(ValidationMode::Off, &[]),
            &[],
            &Paths,
        );
        assert!(
            matches!(not_a_string, Assessed::Refused { .. }),
            "{not_a_string:?}"
        );
    }

    #[test]
    fn each_mode_asks_for_what_the_spec_says() {
        let read = ToolPolicy {
            read_only: true,
            ..unknown_policy("files.read")
        };
        let write = unknown_policy("files.write");
        let cases = [
            (ValidationMode::Off, [false, false, false]),
            (ValidationMode::Sensitive, [true, false, false]),
            (ValidationMode::Actions, [true, true, false]),
            (ValidationMode::All, [true, true, true]),
        ];
        for (mode, expected) in cases {
            let asked = [&delete_policy(), &write, &read].map(|policy| {
                planned(assess_in(
                    delete("/a.txt"),
                    policy,
                    &settings(mode, &[]),
                    &[],
                    &Paths,
                ))
                .needs_validation
            });
            assert_eq!(asked, expected, "{mode:?}");
        }
    }

    #[test]
    fn an_allow_rule_skips_the_card_and_a_deny_rule_refuses() {
        let allow = PermissionRule {
            tool: "files.delete".to_owned(),
            argument: Some("/path".to_owned()),
            pattern: Some("/real/drafts/*".to_owned()),
            effect: Decision::Allow,
        };
        let asked = planned(assess_in(
            delete("/link/drafts/a.txt"),
            &delete_policy(),
            &settings(ValidationMode::All, std::slice::from_ref(&allow)),
            &[],
            &Paths,
        ));
        assert!(!asked.needs_validation);
        let deny = PermissionRule {
            effect: Decision::Deny,
            ..allow
        };
        let refused = assess_in(
            delete("/real/drafts/a.txt"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[deny]),
            &[],
            &Paths,
        );
        assert!(matches!(refused, Assessed::Refused { .. }), "{refused:?}");
    }

    #[test]
    fn confirm_when_asks_only_when_its_argument_is_given() {
        let invite = ToolPolicy {
            name: "agenda.create".to_owned(),
            confirm: Some(PermissionReason::Invite),
            confirm_when: Some("/attendees".to_owned()),
            read_only: false,
            summary: Some("Créer {/title}".to_owned()),
            paths: Vec::new(),
        };
        let event = |attendees: Value| ToolCall {
            tool: "agenda.create".to_owned(),
            arguments: json!({ "title": "Point", "attendees": attendees }),
            ..delete("/x")
        };
        let mode = settings(ValidationMode::Sensitive, &[]);
        let alone = planned(assess_in(event(json!([])), &invite, &mode, &[], &Paths));
        let with_paul = planned(assess_in(
            event(json!(["paul@x.fr"])),
            &invite,
            &mode,
            &[],
            &Paths,
        ));
        assert!(!alone.needs_validation);
        assert!(with_paul.needs_validation);
        assert_eq!(with_paul.summary, "Créer Point");
    }

    #[test]
    fn fills_a_template() {
        let arguments = json!({ "q": "météo", "n": 3 });
        assert_eq!(
            fill("Chercher « {/q} » ({/n})", &arguments),
            "Chercher « météo » (3)"
        );
        assert_eq!(fill("{/absent}!", &arguments), "!");
        assert_eq!(fill("no brace {", &arguments), "no brace {");
    }
}
