use std::io;
use std::path::PathBuf;

use jarvis_protocol::{
    Localized, PermissionRule, PluginId, ToolAccess, ToolCallId, ToolLabel, ToolPolicy, ToolRules,
};
use serde_json::json;

use super::*;

mod asked;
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

fn settings(rules: &[PermissionRule]) -> Rules {
    Rules::compile(rules).unwrap()
}

/// A rule on the whole `tool`: its permission (ADR-0084).
fn whole(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        argument: None,
        pattern: None,
        effect,
    }
}

/// The rules of each permission `tool` can have: its default, « Toujours »
/// and « Demander ».
fn every_permission(tool: &str) -> [Rules; 3] {
    [
        settings(&[]),
        settings(&[whole(tool, Decision::Allow)]),
        settings(&[whole(tool, Decision::Ask)]),
    ]
}

fn assess_in(
    call: ToolCall,
    policy: &ToolPolicy,
    settings: &Rules,
    protected: &[PathBuf],
    resolver: &dyn PathResolver,
) -> Assessed {
    assess_in_lang(Lang::Fr, call, policy, settings, protected, resolver)
}

fn assess_in_lang(
    lang: Lang,
    call: ToolCall,
    policy: &ToolPolicy,
    settings: &Rules,
    protected: &[PathBuf],
    resolver: &dyn PathResolver,
) -> Assessed {
    let protected: Vec<_> = protected.iter().map(|f| FolderKey::new(f)).collect();
    let folders = Folders {
        data: &FolderKey::new(Path::new("/data/jarvis")),
        models: &FolderKey::new(Path::new("/models/Jarvis/models")),
        installation: &[FolderKey::new(Path::new("/apps/jarvis"))],
        forbidden: &[FolderKey::new(Path::new("/real/secret/vault"))],
        protected: &protected,
    };
    // The tests write what a manifest says; the gate judges it parsed.
    let rules = ToolRules::try_from(policy.clone()).expect("a policy the manifest's check accepts");
    assess(call, &rules, lang, settings, &folders, resolver)
}

/// A summary template, in English and in French.
fn summary(en: &str, fr: &str) -> Localized {
    Localized {
        en: en.to_owned(),
        fr: fr.to_owned(),
    }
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
        ids: Vec::new(),
        name: "files.delete".to_owned(),
        confirm: Some(PermissionReason::DeleteFile),
        confirm_when: None,
        access: ToolAccess::Changes,
        summary: Some(summary("Delete {/path}", "Supprimer {/path}")),
        paths: vec!["/path".to_owned()],
        always_allow_by: None,
        untrusted_output: false,
        live_data: false,
        opens: Vec::new(),
        shows_screen: false,
        slow: None,
        label: None,
    }
}

fn planned(assessed: Assessed) -> PlannedCall {
    match assessed {
        Assessed::Planned(planned, _) => planned,
        Assessed::Refused { reason, .. } => panic!("refused: {reason}"),
    }
}

/// Asked: a protected folder, whatever the tool's permission.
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
    let off = settings(&[]);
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
fn a_link_into_a_protected_folder_is_asked_whatever_the_tool_s_permission() {
    let protected = [PathBuf::from("/real/secret")];
    for rules in every_permission("files.delete") {
        assert_asked(assess_in(
            delete("/link/secret/key"),
            &delete_policy(),
            &rules,
            &protected,
            &Paths,
        ));
    }
    // A sibling folder with the same prefix is not inside.
    let sibling = assess_in(
        delete("/real/secrets-not/key"),
        &delete_policy(),
        &settings(&[]),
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
        &settings(&[
            rule(Decision::Allow),
            whole("files.delete", Decision::Allow),
        ]),
        &protected,
        &Paths,
    ));
    let denied = assess_in(
        delete("/real/secret/key"),
        &delete_policy(),
        &settings(&[rule(Decision::Deny)]),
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
    // Not in the protected list, the tool set to « Toujours »: still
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
        &settings(&[allow]),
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
        &settings(&[]),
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
        &settings(&[]),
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
        &settings(&[]),
        &[],
        &Paths,
    );
    assert!(
        matches!(not_a_string, Assessed::Refused { .. }),
        "{not_a_string:?}"
    );
}

#[test]
fn each_tool_asks_by_default_only_with_a_reason_to_confirm() {
    // Neither confirms: one only reads, one changes something.
    let read = plain("files.read");
    let write = ToolPolicy {
        access: ToolAccess::Changes,
        ..plain("files.write")
    };
    // Its default, then « Toujours », then « Demander ».
    let [default, always, ask] = every_permission("files.delete");
    let cases = [
        (default, [true, false, false]),
        (always, [false, false, false]),
        (ask, [true, true, true]),
    ];
    for (rules, expected) in cases {
        let asked = [&delete_policy(), &write, &read].map(|policy| {
            planned(assess_in(delete("/a.txt"), policy, &rules, &[], &Paths)).needs_validation
        });
        assert_eq!(asked, expected, "{rules:?}");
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
        &settings(std::slice::from_ref(&allow)),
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
        &settings(&[deny]),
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
        access: ToolAccess::Changes,
        summary: Some(summary("Create {/title}", "Créer {/title}")),
        paths: Vec::new(),
        ids: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        live_data: false,
        opens: Vec::new(),
        shows_screen: false,
        slow: None,
        label: None,
    };
    let event = |attendees: Value| ToolCall {
        tool: "agenda.create".to_owned(),
        arguments: json!({ "title": "Point", "attendees": attendees }),
        ..delete("/x")
    };
    let rules = settings(&[]);
    let alone = planned(assess_in(event(json!([])), &invite, &rules, &[], &Paths));
    let with_paul = planned(assess_in(
        event(json!(["paul@x.fr"])),
        &invite,
        &rules,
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
        access: if shallow {
            ToolAccess::ReadsShallow
        } else {
            ToolAccess::Reads
        },
        summary: Some(summary("Read {/path}", "Lire {/path}")),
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
fn a_path_in_the_models_folder_is_refused_even_when_absent() {
    let off = settings(&[]);
    for (path, why) in [
        (
            "/models/Jarvis/models/model.gguf",
            "is in Jarvis's models folder",
        ),
        ("/models/Jarvis/models", "is in Jarvis's models folder"),
        ("/models/Jarvis", "holds Jarvis's models folder"),
    ] {
        let assessed = assess_in(delete(path), &delete_policy(), &off, &[], &Paths);
        match assessed {
            Assessed::Refused { reason, .. } => assert!(reason.contains(why), "{path}: {reason}"),
            Assessed::Planned(planned, _) => panic!("{path} planned: {planned:?}"),
        }
    }
}

#[test]
fn a_read_that_may_walk_a_parent_of_the_data_or_a_forbidden_folder_is_refused() {
    // Not `shallow`: the gate cannot know the tool stays at one level, so
    // it fails closed, as for a change (ADR-0054).
    let off = settings(&[]);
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
fn a_read_that_may_walk_a_parent_of_a_protected_folder_is_asked_whatever_its_permission() {
    let protected = [PathBuf::from("/home/me/.ssh")];
    for rules in every_permission("files.list") {
        assert_asked(assess_in(
            read("/home/me"),
            &reads_policy(false),
            &rules,
            &protected,
            &Paths,
        ));
    }
}

#[test]
fn a_shallow_read_of_a_parent_folder_is_not_judged() {
    let off = settings(&[]);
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
fn pause_and_stop_take_no_argument_at_the_gate() {
    for tool in [quiet_tool::LISTEN_PAUSE, quiet_tool::TURN_STOP] {
        let mut call = crate::permissions::test_support::call(jarvis_protocol::CORE_PLUGIN, tool);
        assert_eq!(check_core_arguments(&call), Ok(()), "{tool}");
        call.arguments = json!({ "minutes": 10 });
        assert!(check_core_arguments(&call).is_err(), "{tool}");
    }
}

/// A plugin's tool that only reads, with nothing to confirm.
fn plain(name: &str) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        confirm: None,
        confirm_when: None,
        access: ToolAccess::Reads,
        summary: None,
        paths: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        live_data: false,
        opens: Vec::new(),
        shows_screen: false,
        slow: None,
        label: None,
    }
}

mod held;
