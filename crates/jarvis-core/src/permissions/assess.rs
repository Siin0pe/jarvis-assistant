//! One tool call, assessed alone (spec §6.6): its paths canonicalized and
//! checked against Jarvis's data folder, refused, and the protected folders,
//! asked (rule 1, ADR-0028, ADR-0054), the rules applied, and whether the user
//! validates it, given the validation mode (rule 2, ADR-0010). Nothing here
//! waits or publishes.

use std::path::Path;

use jarvis_protocol::{
    Decision, PermissionReason, PlannedCall, ToolCall, ToolPolicy, ValidationMode,
};
use serde_json::Value;

use super::ports::PathResolver;
use super::rules::Rules;
use crate::memory_tool;
use crate::plugins_tool;
use crate::settings_tool;

mod folders;
mod policy;
mod shown;
mod summary;

use folders::Place;
pub(super) use folders::{FolderKey, Folders};
pub(super) use policy::{core_policy, is_core};
use shown::shown;
use summary::fill;

/// A call assessed: what the plan shows of it, or why it is refused.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Assessed {
    /// It may run, after the user's validation when `needs_validation`.
    Planned(PlannedCall),
    /// It never runs: Jarvis's data folder, a folder the user forbids, a
    /// rule, a bad path.
    Refused {
        /// The call, as the model sent it.
        call: ToolCall,
        /// Why, for the model.
        reason: String,
    },
}

/// Assesses `call` under `policy`, the validation `mode`, the `rules` and
/// the `folders`. Blocking: it resolves paths on the file system.
pub(super) fn assess(
    mut call: ToolCall,
    policy: &ToolPolicy,
    mode: ValidationMode,
    rules: &Rules,
    folders: &Folders<'_>,
    resolver: &dyn PathResolver,
) -> Assessed {
    // Rule 1, on the canonical paths, which are also what the tool gets.
    let mut canonical_paths = Vec::with_capacity(policy.paths.len());
    let mut in_protected = false;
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
        match folders.place(Path::new(&canonical), !policy.read_only) {
            // Jarvis's own settings: a « oui » obtained by a text the model
            // read would let it rewrite its own permissions.
            Place::Data => {
                return refused(call, format!("{canonical} is in Jarvis's data folder"));
            }
            // The user's own choice, made in the settings: no question.
            Place::Forbidden => {
                return refused(call, format!("{canonical} is in a folder the user forbids"));
            }
            // Deleting or moving the folder takes what it holds along.
            Place::HoldsData => {
                return refused(call, format!("{canonical} holds Jarvis's data folder"));
            }
            Place::HoldsForbidden => {
                return refused(call, format!("{canonical} holds a folder the user forbids"));
            }
            Place::Protected => in_protected = true,
            Place::Elsewhere => {}
        }
        canonical_paths.push((pointer, canonical));
    }
    for (pointer, canonical) in canonical_paths {
        if let Some(value) = call.arguments.pointer_mut(pointer) {
            *value = Value::String(canonical);
        }
    }

    // A setting the model may not change, or a value that is not one, is
    // refused with no question: no « oui » can widen what the model may do
    // (JAR-192).
    let sensitive = match settings_tool::needs_card(&call) {
        Ok(sensitive) => sensitive,
        Err(reason) => return refused(call, reason),
    };
    // A preference the model may not remember (blank, too long, an unknown
    // field) is refused with no question, like a setting it may not change.
    if let Err(reason) = memory_tool::check(&call).and_then(|()| plugins_tool::check(&call)) {
        return refused(call, reason);
    }

    let effect = rules.effect(&call, policy);
    if effect == Some(Decision::Deny) {
        return refused(call, "a permission rule refuses it".to_owned());
    }
    // A protected folder or a sensitive setting is asked in every mode,
    // whatever a rule allows.
    let reason = if in_protected {
        Some(PermissionReason::ProtectedFolder)
    } else if sensitive {
        Some(PermissionReason::SensitiveSetting)
    } else {
        confirm_reason(&call, policy)
    };
    let needs_validation = in_protected
        || sensitive
        || effect != Some(Decision::Allow)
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
    let shown = shown(&call, policy, needs_validation, reason);
    Assessed::Planned(PlannedCall {
        call,
        summary,
        read_only: policy.read_only,
        reason,
        needs_validation,
        value: shown.value,
        folder: shown.folder,
        always: shown.always,
    })
}

/// A tool its plugin's manifest does not describe is refused with no
/// question (ADR-0053): the gate knows neither what it does nor which of its
/// arguments are paths, so a « oui » could open Jarvis's data folder.
pub(super) fn undescribed(call: ToolCall) -> Assessed {
    // Also a plugin disabled during the turn: its policies are gone.
    let reason = "its plugin is not enabled, or its manifest does not describe it";
    refused(call, reason.to_owned())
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

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;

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
        let protected: Vec<_> = protected.iter().map(|f| FolderKey::new(f)).collect();
        let folders = Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            forbidden: &[FolderKey::new(Path::new("/real/secret/vault"))],
            protected: &protected,
        };
        assess(call, policy, settings.0, &settings.1, &folders, resolver)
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
            always_allow_by: None,
            untrusted_output: false,
        }
    }

    fn planned(assessed: Assessed) -> PlannedCall {
        match assessed {
            Assessed::Planned(planned) => planned,
            Assessed::Refused { reason, .. } => panic!("refused: {reason}"),
        }
    }

    /// Asked: a protected folder, in every mode, `off` included.
    fn assert_asked(assessed: Assessed) {
        let planned = planned(assessed);
        assert!(planned.needs_validation, "{planned:?}");
        assert_eq!(planned.reason, Some(PermissionReason::ProtectedFolder));
        assert_eq!(planned.call.decision, Some(Decision::Ask));
    }

    #[test]
    fn a_link_into_a_protected_folder_is_asked_in_every_mode() {
        let protected = [PathBuf::from("/real/secret")];
        for mode in [
            ValidationMode::Off,
            ValidationMode::Sensitive,
            ValidationMode::Actions,
            ValidationMode::All,
        ] {
            assert_asked(assess_in(
                delete("/link/secret/key"),
                &delete_policy(),
                &settings(mode, &[]),
                &protected,
                &Paths,
            ));
        }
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
    fn a_rule_that_allows_does_not_skip_the_question_and_one_that_denies_refuses() {
        let protected = [PathBuf::from("/real/secret")];
        let rule = |effect| PermissionRule {
            tool: "files.delete".to_owned(),
            argument: Some("/path".to_owned()),
            pattern: Some("/real/secret/*".to_owned()),
            effect,
        };
        assert_asked(assess_in(
            delete("/real/secret/key"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[rule(Decision::Allow)]),
            &protected,
            &Paths,
        ));
        let denied = assess_in(
            delete("/real/secret/key"),
            &delete_policy(),
            &settings(ValidationMode::Off, &[rule(Decision::Deny)]),
            &protected,
            &Paths,
        );
        assert!(matches!(denied, Assessed::Refused { .. }), "{denied:?}");
    }

    #[test]
    fn the_core_s_own_results_are_not_text_from_outside() {
        assert!(!core_policy("ui.show").untrusted_output);
    }

    #[test]
    fn jarvis_data_folder_is_refused_whatever_the_rules_and_the_list() {
        // Not in the protected list, allowed by a rule, mode `off`: still
        // refused, so no « oui » can open Jarvis's own settings.
        let allow = PermissionRule {
            tool: "files.delete".to_owned(),
            argument: None,
            pattern: None,
            effect: Decision::Allow,
        };
        let assessed = assess_in(
            delete("/data/jarvis/permissions.toml"),
            &ToolPolicy {
                confirm: None,
                ..delete_policy()
            },
            &settings(ValidationMode::Off, &[allow]),
            &[],
            &Paths,
        );
        assert!(
            matches!(&assessed, Assessed::Refused { reason, .. } if reason.contains("data folder")),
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
        // Neither confirms: one only reads, one changes something.
        let read = core_policy("files.read");
        let write = ToolPolicy {
            read_only: false,
            ..core_policy("files.write")
        };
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
            always_allow_by: None,
            untrusted_output: false,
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
}
