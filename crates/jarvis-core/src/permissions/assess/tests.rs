use std::io;
use std::path::PathBuf;

use jarvis_protocol::{
    Localized, PathLookup, PermissionRule, PluginId, ToolAsk, ToolCallId, ToolEffect, ToolLabel,
    ToolPolicy, ToolRules,
};
use serde_json::json;

use super::*;

mod asked;
mod filled;
mod said;

const READ_EFFECT: ToolEffect = ToolEffect {
    changes: false,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const CHANGE_EFFECT: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const DELETE_EFFECT: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: false,
    ask: ToolAsk::Default,
};

const EACH_TIME_EFFECT: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: true,
    ask: ToolAsk::EachTime,
};

/// Resolves a path to itself, after the folder `/real` stands in for
/// the link `/link`; refuses a relative path.
#[derive(Debug)]
struct Paths;

impl PathResolver for Paths {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> io::Result<String> {
        if !path.starts_with('/') {
            return Err(io::Error::other("relative path"));
        }
        Ok(path.replacen("/link", "/real", 1).replace("/./", "/"))
    }

    /// A folder called `full` holds something; `unreadable` cannot be read.
    fn holds_entries(&self, path: &str) -> io::Result<bool> {
        if path.ends_with("/unreadable") {
            return Err(io::Error::other("access denied"));
        }
        Ok(path.ends_with("/full"))
    }
}

fn settings(rules: &[PermissionRule]) -> Rules {
    Rules::new(rules).unwrap()
}

/// A rule on the whole `tool`: its permission (ADR-0239).
fn whole(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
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
        startup: &[],
        filled_deletion: true,
    };
    // The tests write what a manifest says; the gate judges it parsed.
    let rules = ToolRules::try_from(policy.clone()).expect("a policy the manifest's check accepts");
    assess(
        call,
        &rules,
        lang,
        settings,
        &folders,
        resolver,
        &jarvis_protocol::mock::known_services(),
    )
}

/// A summary template, in English and in French.
fn summary(en: &str, fr: &str) -> Localized {
    Localized::en_fr(en, fr)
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
        effect: DELETE_EFFECT,
        confirm_when: None,
        shallow: false,
        summary: Some(summary("Delete {/path}", "Supprimer {/path}")),
        paths: vec!["/path".to_owned()],
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
        card: Vec::new(),
    }
}

fn planned(assessed: Assessed) -> PlannedCall {
    match assessed {
        Assessed::Planned(planned, _) => planned,
        Assessed::Refused { reason, .. } => panic!("refused: {reason}"),
        Assessed::FolderDeletionOff(call) => panic!("off: {call:?}"),
    }
}

fn refusal_of(assessed: Assessed) -> String {
    match assessed {
        Assessed::Refused { reason, .. } => reason,
        other => panic!("not refused: {other:?}"),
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
    let label = ToolLabel::en_fr("Delete a file", "Supprimer un fichier");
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
        Assessed::FolderDeletionOff(call) => panic!("off: {call:?}"),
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
    assert_asked(assess_in(
        delete("/real/secret/key"),
        &delete_policy(),
        &settings(&[whole("files.delete", Decision::Allow)]),
        &protected,
        &Paths,
    ));
    let denied = assess_in(
        delete("/real/secret/key"),
        &delete_policy(),
        &settings(&[whole("files.delete", Decision::Deny)]),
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
        effect: Decision::Allow,
    };
    let assessed = assess_in(
        delete("/data/jarvis/permissions.toml"),
        &ToolPolicy {
            effect: CHANGE_EFFECT,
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
    assert_eq!(planned.reason, None);
    assert_eq!(planned.effect, DELETE_EFFECT);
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
        effect: CHANGE_EFFECT,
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
    let asked = planned(assess_in(
        delete("/link/drafts/a.txt"),
        &delete_policy(),
        &settings(&[whole("files.delete", Decision::Allow)]),
        &[],
        &Paths,
    ));
    assert!(!asked.needs_validation);
    let refused = assess_in(
        delete("/real/drafts/a.txt"),
        &delete_policy(),
        &settings(&[whole("files.delete", Decision::Deny)]),
        &[],
        &Paths,
    );
    assert!(matches!(refused, Assessed::Refused { .. }), "{refused:?}");
}

/// A tool that only reads the path it is given.
fn reads_policy(shallow: bool) -> ToolPolicy {
    ToolPolicy {
        name: "files.list".to_owned(),
        effect: READ_EFFECT,
        shallow,
        summary: Some(summary("Read {/path}", "Lire {/path}")),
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
        let reason = refusal_of(assessed);
        assert!(reason.contains(why), "{path}: {reason}");
    }
}

#[test]
fn a_read_that_may_walk_a_parent_of_the_data_or_a_forbidden_folder_is_refused() {
    // Not `shallow`: the gate cannot know the tool stays at one level, so
    // it fails closed, as for a change (ADR-0240).
    let off = settings(&[]);
    for (path, why) in [
        ("/data", "holds Jarvis's data folder"),
        ("/real/secret", "holds a folder the user forbids"),
    ] {
        let assessed = assess_in(read(path), &reads_policy(false), &off, &[], &Paths);
        let reason = refusal_of(assessed);
        assert!(reason.contains(why), "{path}: {reason}");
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
fn a_shallow_read_inside_a_guarded_folder_is_still_asked_or_refused() {
    let off = settings(&[]);
    let protected = [PathBuf::from("/home/me/.ssh")];
    assert_asked(assess_in(
        read("/home/me/.ssh"),
        &reads_policy(true),
        &off,
        &protected,
        &Paths,
    ));
    let assessed = assess_in(read("/data/jarvis"), &reads_policy(true), &off, &[], &Paths);
    let reason = refusal_of(assessed);
    assert!(reason.contains("Jarvis's data folder"), "{reason}");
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
        assert_eq!(
            check_core_arguments(&call, &jarvis_protocol::mock::known_services()),
            Ok(()),
            "{tool}"
        );
        call.arguments = json!({ "minutes": 10 });
        assert!(
            check_core_arguments(&call, &jarvis_protocol::mock::known_services()).is_err(),
            "{tool}"
        );
    }
}

/// A plugin's tool that only reads, with nothing to confirm.
fn plain(name: &str) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        effect: READ_EFFECT,
        confirm_when: None,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
        card: Vec::new(),
    }
}

/// Resolves dictated folder names only under [`PathLookup::SpokenFolders`].
#[derive(Debug)]
struct SpokenPaths;

impl PathResolver for SpokenPaths {
    fn canonicalize(&self, path: &str, lookup: PathLookup) -> io::Result<String> {
        let base = Paths.canonicalize(path, lookup)?;
        match lookup {
            PathLookup::Exact => Ok(base),
            PathLookup::SpokenFolders => Ok(base
                .replacen("/desktop/Jarvis assistant", "/desktop/jarvis-assistant", 1)
                .replacen("/desktop/Secret folder", "/home/me/.ssh", 1)
                .replacen("/desktop/Data folder", "/data/jarvis", 1)),
        }
    }

    fn holds_entries(&self, path: &str) -> io::Result<bool> {
        Paths.holds_entries(path)
    }
}

fn open_folder_policy() -> ToolPolicy {
    ToolPolicy {
        name: "folder.open".to_owned(),
        effect: CHANGE_EFFECT,
        path_lookup: Some(PathLookup::SpokenFolders),
        summary: Some(summary("Open {/path}", "Ouvrir {/path}")),
        ..delete_policy()
    }
}

fn open_folder_call(path: &str) -> ToolCall {
    ToolCall {
        plugin_id: PluginId::new("jarvis.other"),
        tool: "folder.open".to_owned(),
        ..delete(path)
    }
}

#[test]
fn reads_and_declared_spoken_lookup_resolve_dictated_folders() {
    let off = settings(&[]);
    let search_policy = ToolPolicy {
        name: "files.search".to_owned(),
        effect: READ_EFFECT,
        summary: Some(summary("Search {/path}", "Chercher dans {/path}")),
        ..delete_policy()
    };
    let read_file_policy = reads_policy(false);
    let list_policy = reads_policy(true);
    let open_policy = open_folder_policy();

    for (call, policy, expected) in [
        (
            read("/desktop/Jarvis assistant"),
            &list_policy,
            "/desktop/jarvis-assistant",
        ),
        (
            ToolCall {
                tool: "files.read".to_owned(),
                ..delete("/desktop/Jarvis assistant/notes.txt")
            },
            &read_file_policy,
            "/desktop/jarvis-assistant/notes.txt",
        ),
        (
            ToolCall {
                tool: "files.search".to_owned(),
                ..delete("/desktop/Jarvis assistant")
            },
            &search_policy,
            "/desktop/jarvis-assistant",
        ),
        (
            open_folder_call("/desktop/Jarvis assistant"),
            &open_policy,
            "/desktop/jarvis-assistant",
        ),
    ] {
        let planned = planned(assess_in(call, policy, &off, &[], &SpokenPaths));
        assert_eq!(planned.call.arguments["path"], expected);
    }
}

#[test]
fn changing_tools_without_declared_spoken_lookup_stay_exact() {
    let off = settings(&[]);
    // Changing tools without `pathLookup = "spokenFolders"` stay exact, even
    // when named `system.open_folder`: the manifest decides, never a tool name.
    let write_policy = ToolPolicy {
        name: "files.write".to_owned(),
        effect: CHANGE_EFFECT,
        ..delete_policy()
    };
    let move_policy = ToolPolicy {
        name: "files.move".to_owned(),
        effect: CHANGE_EFFECT,
        paths: vec!["/from".to_owned(), "/to".to_owned()],
        ..delete_policy()
    };
    let undeclared_open = ToolPolicy {
        name: "system.open_folder".to_owned(),
        path_lookup: None,
        ..open_folder_policy()
    };
    let write_planned = planned(assess_in(
        ToolCall {
            tool: "files.write".to_owned(),
            ..delete("/desktop/Jarvis assistant/note.txt")
        },
        &write_policy,
        &off,
        &[],
        &SpokenPaths,
    ));
    assert_eq!(
        write_planned.call.arguments["path"],
        "/desktop/Jarvis assistant/note.txt"
    );
    let move_planned = planned(assess_in(
        ToolCall {
            tool: "files.move".to_owned(),
            arguments: json!({
                "from": "/desktop/notes-2",
                "to": "/desktop/Jarvis assistant",
            }),
            ..delete("/desktop/notes-2")
        },
        &move_policy,
        &off,
        &[],
        &SpokenPaths,
    ));
    assert_eq!(
        move_planned.call.arguments["to"],
        "/desktop/Jarvis assistant"
    );
    let delete_planned = planned(assess_in(
        delete("/desktop/Jarvis assistant"),
        &delete_policy(),
        &off,
        &[],
        &SpokenPaths,
    ));
    assert_eq!(
        delete_planned.call.arguments["path"],
        "/desktop/Jarvis assistant"
    );
    let exact_open = planned(assess_in(
        ToolCall {
            plugin_id: PluginId::new("jarvis.system"),
            tool: "system.open_folder".to_owned(),
            ..delete("/desktop/Jarvis assistant")
        },
        &undeclared_open,
        &off,
        &[],
        &SpokenPaths,
    ));
    assert_eq!(
        exact_open.call.arguments["path"],
        "/desktop/Jarvis assistant"
    );
}

#[test]
fn permissions_are_judged_on_the_resolved_path_and_open_folder_keeps_its_level() {
    let protected = [PathBuf::from("/home/me/.ssh")];
    let list_policy = reads_policy(true);
    let open_policy = open_folder_policy();
    let off = settings(&[]);

    // A dictated name resolving into a protected folder asks on the resolved path.
    for (call, policy) in [
        (read("/desktop/Secret folder"), &list_policy),
        (open_folder_call("/desktop/Secret folder"), &open_policy),
    ] {
        let assessed = assess_in(call, policy, &off, &protected, &SpokenPaths);
        let planned = planned(assessed);
        assert!(planned.needs_validation, "{planned:?}");
        assert_eq!(planned.reason, Some(PermissionReason::ProtectedFolder));
        assert_eq!(planned.call.arguments["path"], "/home/me/.ssh");
        assert!(
            planned.summary.contains("/home/me/.ssh"),
            "{}",
            planned.summary
        );
        assert!(
            !planned.summary.contains("Secret folder"),
            "{}",
            planned.summary
        );
    }

    // A dictated name resolving into Jarvis's data folder is refused on it.
    for (call, policy) in [
        (read("/desktop/Data folder"), &list_policy),
        (open_folder_call("/desktop/Data folder"), &open_policy),
    ] {
        let reason = refusal_of(assess_in(call, policy, &off, &[], &SpokenPaths));
        assert!(reason.contains("/data/jarvis"), "{reason}");
    }

    // A changing tool with `pathLookup = "spokenFolders"` keeps its announcement
    // and permission levels.
    let default_open = planned(assess_in(
        open_folder_call("/desktop/Jarvis assistant"),
        &open_policy,
        &off,
        &[],
        &SpokenPaths,
    ));
    assert!(!default_open.read_only);
    assert!(!default_open.needs_validation);
    assert_eq!(default_open.call.decision, Some(Decision::Allow));
    assert_eq!(default_open.summary, "Ouvrir /desktop/jarvis-assistant");

    let asked_open = planned(assess_in(
        open_folder_call("/desktop/Jarvis assistant"),
        &open_policy,
        &settings(&[whole("folder.open", Decision::Ask)]),
        &[],
        &SpokenPaths,
    ));
    assert!(asked_open.needs_validation);
    assert_eq!(asked_open.call.decision, Some(Decision::Ask));
    assert_eq!(asked_open.summary, "Ouvrir /desktop/jarvis-assistant");

    let denied_open = assess_in(
        open_folder_call("/desktop/Jarvis assistant"),
        &open_policy,
        &settings(&[whole("folder.open", Decision::Deny)]),
        &[],
        &SpokenPaths,
    );
    assert!(
        matches!(denied_open, Assessed::Refused { .. }),
        "{denied_open:?}"
    );
}

mod held;
