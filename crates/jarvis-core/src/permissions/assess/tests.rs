use std::io;
use std::path::PathBuf;

use jarvis_protocol::{PermissionRule, PluginId, ToolCallId, ToolLabel};
use serde_json::json;

use super::*;

mod said;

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
        installation: &[FolderKey::new(Path::new("/apps/jarvis"))],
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
        label: None,
    }
}

fn delete_policy() -> ToolPolicy {
    ToolPolicy {
        name: "files.delete".to_owned(),
        confirm: Some(PermissionReason::DeleteFile),
        confirm_when: None,
        read_only: false,
        shallow: false,
        summary: Some("Supprimer {/path}".to_owned()),
        paths: vec!["/path".to_owned()],
        always_allow_by: None,
        untrusted_output: false,
        label: None,
    }
}

fn planned(assessed: Assessed) -> PlannedCall {
    match assessed {
        Assessed::Planned(planned, _) => planned,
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
fn the_call_s_label_is_the_declaration_s_even_when_refused() {
    let label = ToolLabel {
        en: "Delete a file".to_owned(),
        fr: "Supprimer un fichier".to_owned(),
    };
    let policy = ToolPolicy {
        label: Some(label.clone()),
        ..delete_policy()
    };
    let off = settings(ValidationMode::Off, &[]);
    let planned = planned(assess_in(delete("/tmp/a"), &policy, &off, &[], &Paths));
    assert_eq!(planned.call.label, Some(label.clone()));
    match assess_in(delete("relative"), &policy, &off, &[], &Paths) {
        Assessed::Refused { call, .. } => assert_eq!(call.label, Some(label)),
        Assessed::Planned(planned, _) => panic!("planned: {planned:?}"),
    }
    // A label the call came with does not survive a tool that has none.
    let mut forged = delete("/tmp/a");
    forged.label = planned.call.label;
    let unnamed = delete_policy();
    let assessed = assess_in(forged, &unnamed, &off, &[], &Paths);
    assert!(matches!(assessed, Assessed::Planned(p, _) if p.call.label.is_none()));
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
    assert!(matches!(sibling, Assessed::Planned(..)), "{sibling:?}");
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
    assert!(
        !core_policy("ui.show")
            .expect("a core tool")
            .untrusted_output
    );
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
    let read = plain("files.read");
    let write = ToolPolicy {
        read_only: false,
        ..plain("files.write")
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
        shallow: false,
        summary: Some("Créer {/title}".to_owned()),
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        label: None,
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

/// A tool that only reads the path it is given.
fn reads_policy(shallow: bool) -> ToolPolicy {
    ToolPolicy {
        name: "files.list".to_owned(),
        read_only: true,
        shallow,
        summary: Some("Lire {/path}".to_owned()),
        confirm: None,
        ..delete_policy()
    }
}

fn read(path: &str) -> ToolCall {
    ToolCall {
        tool: "files.list".to_owned(),
        ..delete(path)
    }
}

#[test]
fn a_read_that_may_walk_a_parent_of_the_data_or_a_forbidden_folder_is_refused() {
    // Not `shallow`: the gate cannot know the tool stays at one level, so
    // it fails closed, as for a change (ADR-0054).
    let off = settings(ValidationMode::Off, &[]);
    for (path, why) in [
        ("/data", "holds Jarvis's data folder"),
        ("/real/secret", "holds a folder the user forbids"),
    ] {
        let assessed = assess_in(read(path), &reads_policy(false), &off, &[], &Paths);
        match assessed {
            Assessed::Refused { reason, .. } => assert!(reason.contains(why), "{path}: {reason}"),
            Assessed::Planned(planned, _) => panic!("{path} planned: {planned:?}"),
        }
    }
}

#[test]
fn a_read_that_may_walk_a_parent_of_a_protected_folder_is_asked_in_every_mode() {
    let protected = [PathBuf::from("/home/me/.ssh")];
    for mode in [ValidationMode::Off, ValidationMode::All] {
        assert_asked(assess_in(
            read("/home/me"),
            &reads_policy(false),
            &settings(mode, &[]),
            &protected,
            &Paths,
        ));
    }
}

#[test]
fn a_shallow_read_of_a_parent_folder_is_not_judged() {
    let off = settings(ValidationMode::Off, &[]);
    let protected = [PathBuf::from("/home/me/.ssh")];
    for path in ["/data", "/real/secret", "/home/me"] {
        let assessed = assess_in(read(path), &reads_policy(true), &off, &protected, &Paths);
        let planned = planned(assessed);
        assert!(!planned.needs_validation, "{path}: {planned:?}");
        assert_eq!(
            planned.call.summary.as_deref(),
            Some(&*format!("Lire {path}"))
        );
    }
}

#[test]
fn the_card_of_a_deleted_parent_names_the_protected_folder_that_goes_with_it() {
    let off = settings(ValidationMode::Off, &[]);
    let one = [PathBuf::from("/home/me/.ssh")];
    let planned = planned(assess_in(
        delete("/home/me"),
        &delete_policy(),
        &off,
        &one,
        &Paths,
    ));
    assert_eq!(
        planned.summary,
        "Supprimer /home/me (contient le dossier protégé /home/me/.ssh)"
    );
    assert_eq!(
        planned.call.summary.as_deref(),
        Some(planned.summary.as_str())
    );
    assert_eq!(planned.reason, Some(PermissionReason::ProtectedFolder));

    let two = [
        PathBuf::from("/home/me/.ssh"),
        PathBuf::from("/home/me/docs"),
        PathBuf::from("/elsewhere"),
    ];
    let planned = self::planned(assess_in(
        delete("/home/me"),
        &delete_policy(),
        &off,
        &two,
        &Paths,
    ));
    assert_eq!(
        planned.summary,
        "Supprimer /home/me (contient les dossiers protégés /home/me/.ssh, /home/me/docs)"
    );
    // A path inside a protected folder is asked without the sentence: it
    // holds none.
    let inside = self::planned(assess_in(
        delete("/home/me/.ssh/key"),
        &delete_policy(),
        &off,
        &two,
        &Paths,
    ));
    assert_eq!(inside.summary, "Supprimer /home/me/.ssh/key");
}

#[test]
fn a_protected_folder_held_by_two_paths_is_named_once() {
    let off = settings(ValidationMode::Off, &[]);
    let protected = [PathBuf::from("/home/me/.ssh")];
    let policy = ToolPolicy {
        name: "files.move".to_owned(),
        summary: Some("Déplacer {/from} vers {/to}".to_owned()),
        paths: vec!["/from".to_owned(), "/to".to_owned()],
        ..delete_policy()
    };
    let call = ToolCall {
        tool: "files.move".to_owned(),
        arguments: json!({ "from": "/home", "to": "/home/me" }),
        ..delete("/unused")
    };
    let planned = planned(assess_in(call, &policy, &off, &protected, &Paths));
    assert_eq!(
        planned.summary,
        "Déplacer /home vers /home/me (contient le dossier protégé /home/me/.ssh)"
    );
}

/// A plugin's tool that only reads, with nothing to confirm.
fn plain(name: &str) -> ToolPolicy {
    ToolPolicy {
        name: name.to_owned(),
        confirm: None,
        confirm_when: None,
        read_only: true,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        label: None,
    }
}
