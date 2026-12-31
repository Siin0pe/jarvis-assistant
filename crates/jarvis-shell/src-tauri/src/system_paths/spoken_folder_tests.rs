//! The gate with the real resolver, on dictated folder names (ADR-0092):
//! reading tools and `system.open_folder` resolve an unambiguous dictated
//! folder in one step before the gate judges it, changing tools stay exact,
//! ambiguous names resolve nothing, and permissions always judge and display
//! the resolved canonical path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_core::{EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate, Reviewed, Verdict};
use jarvis_protocol::{
    AlwaysOffer, Command, Decision, Event, Lang, Localized, PathLookup, PermissionReason,
    PermissionRule, PermissionSettings, PluginId, ToolAsk, ToolCall, ToolCallId, ToolEffect,
    ToolPlan, ToolPolicy, TurnId, UserDecision,
};
use tokio_util::sync::CancellationToken;

use super::SystemPaths;
use super::tests::{NoStore, link_folder};

struct Machine {
    _temp: tempfile::TempDir,
    dir: PathBuf,
    bus: EventBus,
    gate: PermissionGate,
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

fn tool_policy(
    name: &str,
    effect: ToolEffect,
    paths: &[&str],
    summary: (&str, &str),
) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        effect,
        confirm_when: None,
        shallow: name == "files.list",
        summary: Some(Localized::en_fr(summary.0, summary.1)),
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
        card: Vec::new(),
    }
}

fn register_tools(gate: &PermissionGate) {
    gate.register(
        &PluginId::new("jarvis.files"),
        vec![
            tool_policy(
                "files.list",
                ToolEffect {
                    changes: false,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/path"],
                ("List {/path}", "Lister {/path}"),
            ),
            tool_policy(
                "files.read",
                ToolEffect {
                    changes: false,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/path"],
                ("Read {/path}", "Lire {/path}"),
            ),
            tool_policy(
                "files.search",
                ToolEffect {
                    changes: false,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/path"],
                ("Search {/path}", "Chercher dans {/path}"),
            ),
            tool_policy(
                "files.write",
                ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/path"],
                ("Write {/path}", "Écrire {/path}"),
            ),
            tool_policy(
                "files.rename",
                ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/folder"],
                ("Rename in {/folder}", "Renommer dans {/folder}"),
            ),
            tool_policy(
                "files.move",
                ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/from", "/to"],
                ("Move {/from} to {/to}", "Déplacer {/from} vers {/to}"),
            ),
            tool_policy(
                "files.delete",
                ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/path"],
                ("Delete {/path}", "Supprimer {/path}"),
            ),
        ],
    );
    gate.register(
        &PluginId::new("jarvis.system"),
        vec![ToolPolicy {
            path_lookup: Some(PathLookup::SpokenFolders),
            ..tool_policy(
                "system.open_folder",
                ToolEffect {
                    changes: true,
                    reversible: true,
                    leaves: false,
                    ask: ToolAsk::Never,
                },
                &["/path"],
                ("Open {/path}", "Ouvrir {/path}"),
            )
        }],
    );
}

fn machine(rules: Vec<PermissionRule>) -> Machine {
    let temp = tempfile::tempdir().unwrap();
    let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
    for folder in [
        "data",
        "models",
        "jarvis-assistant",
        "mes-notes",
        "mes_notes",
        "notes-2",
        "clé-ssh",
        "mon-bureau/.ssh",
    ] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    std::fs::write(dir.join("jarvis-assistant").join("readme.txt"), "hello").unwrap();
    link_folder(&dir.join("mon-bureau").join(".ssh"), &dir.join("mon-lien"));
    link_folder(&dir.join("data"), &dir.join("mon-lien-data"));

    let bus = EventBus::new();
    let gate = PermissionGate::new(
        bus.clone(),
        Arc::new(SystemPaths),
        Arc::new(NoStore),
        OwnFolders {
            data: &text(&dir.join("data")),
            models: &text(&dir.join("models")),
            installation: &[],
        },
        PermissionSettings {
            revision: 0,
            rules,
            protected_folders: vec![
                text(&dir.join("clé-ssh")),
                text(&dir.join("mon-bureau").join(".ssh")),
            ],
            forbidden_folders: Vec::new(),
            folder_deletion: false,
        },
        Arc::new(jarvis_plugins::known_services()),
    )
    .unwrap();
    register_tools(&gate);
    Machine {
        _temp: temp,
        dir,
        bus,
        gate,
    }
}

impl Machine {
    /// Reviews `call`, denying any card that opens, and returns `(card, plan, reviewed)`.
    async fn review(&self, call: ToolCall) -> (Option<ToolPlan>, Option<ToolPlan>, Reviewed) {
        let mut events = self.bus.subscribe();
        let gate = self.gate.clone();
        let mut review = tokio::spawn(async move {
            gate.review(
                &TurnId::new("turn"),
                vec![call],
                &PlanFacts {
                    lang: Lang::Fr,
                    untrusted_sources: &[],
                    settings_now: &HashMap::new(),
                    plugins_off: &HashMap::new(),
                    named: &HashMap::new(),
                    earlier_ids: &[],
                    found: &[],
                },
                &CancellationToken::new(),
            )
            .await
        });
        let mut card = None;
        let mut announced = None;
        let reviewed = loop {
            tokio::select! {
                reviewed = &mut review => break reviewed.unwrap().remove(0),
                event = events.recv() => {
                    match event.unwrap().event {
                        Event::ToolPlan { plan } => announced = Some(plan),
                        Event::PermissionRequest { request } => {
                            self.gate
                                .try_handle(Command::PermissionDecide {
                                    plan_id: request.plan.id.clone(),
                                    decision: UserDecision::Deny,
                                    rejected: Vec::new(),
                                })
                                .await
                                .unwrap();
                            card = Some(request.plan);
                        }
                        _ => {}
                    }
                }
            }
        };
        while let Ok(envelope) = events.try_recv() {
            if let Event::ToolPlan { plan } = envelope.event {
                announced = Some(plan);
            }
        }
        (card, announced, reviewed)
    }

    fn call(plugin: &str, tool: &str, arguments: serde_json::Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("call"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }
}

#[tokio::test]
async fn a_dictated_folder_resolves_in_one_step_for_reads_and_open_folder() {
    let m = machine(Vec::new());
    let real_dir = text(&m.dir.join("jarvis-assistant"));
    let real_file = text(&m.dir.join("jarvis-assistant").join("readme.txt"));

    let (card, _, list) = m
        .review(Machine::call(
            "jarvis.files",
            "files.list",
            serde_json::json!({ "path": text(&m.dir.join("Jarvis assistant")) }),
        ))
        .await;
    assert!(card.is_none());
    assert_eq!(list.verdict, Verdict::Allow);
    assert_eq!(list.call.arguments["path"], real_dir);

    let (card, _, read) = m
        .review(Machine::call(
            "jarvis.files",
            "files.read",
            serde_json::json!({
                "path": text(&m.dir.join("Jarvis assistant").join("readme.txt")),
            }),
        ))
        .await;
    assert!(card.is_none());
    assert_eq!(read.verdict, Verdict::Allow);
    assert_eq!(read.call.arguments["path"], real_file);

    let (card, _, search) = m
        .review(Machine::call(
            "jarvis.files",
            "files.search",
            serde_json::json!({ "path": text(&m.dir.join("Jarvis assistant")) }),
        ))
        .await;
    assert!(card.is_none());
    assert_eq!(search.verdict, Verdict::Allow);
    assert_eq!(search.call.arguments["path"], real_dir);

    // `system.open_folder` resolves in one step, stays announced, and runs
    // without a card by default.
    let (card, announced, open) = m
        .review(Machine::call(
            "jarvis.system",
            "system.open_folder",
            serde_json::json!({ "path": text(&m.dir.join("Jarvis assistant")) }),
        ))
        .await;
    assert!(card.is_none());
    assert_eq!(open.verdict, Verdict::Allow);
    assert_eq!(open.call.arguments["path"], real_dir);
    let announced = announced.expect("system.open_folder is announced");
    assert_eq!(announced.calls[0].summary, format!("Ouvrir {real_dir}"));
}

#[tokio::test]
async fn changing_tools_keep_a_dictated_folder_name_as_written() {
    let m = machine(Vec::new());
    let dictated_note = text(&m.dir.join("Jarvis assistant").join("note.txt"));
    let (_, _, write) = m
        .review(Machine::call(
            "jarvis.files",
            "files.write",
            serde_json::json!({ "path": dictated_note }),
        ))
        .await;
    assert_eq!(write.verdict, Verdict::Allow);
    assert_eq!(write.call.arguments["path"], dictated_note);

    let dictated_folder = text(&m.dir.join("Jarvis assistant"));
    let (_, _, rename) = m
        .review(Machine::call(
            "jarvis.files",
            "files.rename",
            serde_json::json!({ "folder": dictated_folder }),
        ))
        .await;
    assert_eq!(rename.verdict, Verdict::Allow);
    assert_eq!(rename.call.arguments["folder"], dictated_folder);

    let (_, _, delete) = m
        .review(Machine::call(
            "jarvis.files",
            "files.delete",
            serde_json::json!({ "path": dictated_folder }),
        ))
        .await;
    assert_eq!(delete.verdict, Verdict::Allow);
    assert_eq!(delete.call.arguments["path"], dictated_folder);

    // Moving `notes-2` to `notes 2` keeps `notes 2` so renaming remains possible.
    let from = text(&m.dir.join("notes-2"));
    let to = text(&m.dir.join("notes 2"));
    let (_, _, moved) = m
        .review(Machine::call(
            "jarvis.files",
            "files.move",
            serde_json::json!({ "from": from, "to": to }),
        ))
        .await;
    assert_eq!(moved.verdict, Verdict::Allow);
    assert_eq!(moved.call.arguments["from"], from);
    assert_eq!(moved.call.arguments["to"], to);
}

#[tokio::test]
async fn an_ambiguous_dictated_folder_resolves_nothing() {
    let m = machine(Vec::new());
    let ambiguous = text(&m.dir.join("mes notes"));
    for (plugin, tool) in [
        ("jarvis.files", "files.list"),
        ("jarvis.system", "system.open_folder"),
    ] {
        let (card, _, reviewed) = m
            .review(Machine::call(
                plugin,
                tool,
                serde_json::json!({ "path": ambiguous }),
            ))
            .await;
        assert!(card.is_none(), "{tool}");
        assert_eq!(reviewed.verdict, Verdict::Allow, "{tool}");
        assert_eq!(reviewed.call.arguments["path"], ambiguous, "{tool}");
    }
}

#[tokio::test]
async fn permission_card_and_refusal_use_the_resolved_folder_not_the_dictated_text() {
    let m = machine(Vec::new());
    let protected = text(&m.dir.join("clé-ssh"));
    let ssh = text(&m.dir.join("mon-bureau").join(".ssh"));
    let data = text(&m.dir.join("data"));

    // Dictated protected folder asks on the resolved path.
    for (plugin, tool) in [
        ("jarvis.files", "files.list"),
        ("jarvis.system", "system.open_folder"),
    ] {
        let (card, _, reviewed) = m
            .review(Machine::call(
                plugin,
                tool,
                serde_json::json!({ "path": text(&m.dir.join("cle ssh")) }),
            ))
            .await;
        let planned = &card.expect("a card").calls[0];
        assert_eq!(
            planned.reason,
            Some(PermissionReason::ProtectedFolder),
            "{tool}"
        );
        assert_eq!(planned.always, AlwaysOffer::Never, "{tool}");
        assert_eq!(planned.call.arguments["path"], protected, "{tool}");
        assert!(
            planned.summary.contains(&protected),
            "{tool}: {}",
            planned.summary
        );
        assert!(
            !planned.summary.contains("cle ssh"),
            "{tool}: {}",
            planned.summary
        );
        assert_eq!(reviewed.verdict, Verdict::UserRefused, "{tool}");
    }

    // Dictated symlink to a protected folder canonicalizes to the target and asks on it.
    for (plugin, tool) in [
        ("jarvis.files", "files.list"),
        ("jarvis.system", "system.open_folder"),
    ] {
        let (card, _, reviewed) = m
            .review(Machine::call(
                plugin,
                tool,
                serde_json::json!({ "path": text(&m.dir.join("mon lien")) }),
            ))
            .await;
        let planned = &card.expect("a card").calls[0];
        assert_eq!(
            planned.reason,
            Some(PermissionReason::ProtectedFolder),
            "{tool}"
        );
        assert_eq!(planned.always, AlwaysOffer::Never, "{tool}");
        assert_eq!(planned.call.arguments["path"], ssh, "{tool}");
        assert_eq!(reviewed.verdict, Verdict::UserRefused, "{tool}");
    }

    // Dictated symlink to Jarvis's data folder is refused without a card.
    for (plugin, tool) in [
        ("jarvis.files", "files.list"),
        ("jarvis.system", "system.open_folder"),
    ] {
        let (card, _, reviewed) = m
            .review(Machine::call(
                plugin,
                tool,
                serde_json::json!({ "path": text(&m.dir.join("mon lien data")) }),
            ))
            .await;
        assert!(card.is_none(), "{tool}");
        assert!(
            matches!(&reviewed.verdict, Verdict::Refuse { reason } if reason.contains(&data)),
            "{tool}: {:?}",
            reviewed.verdict
        );
    }
}

#[tokio::test]
async fn open_folder_keeps_its_permission_levels_and_parent_guard() {
    let m_ask = machine(vec![PermissionRule {
        tool: "system.open_folder".to_owned(),
        effect: Decision::Ask,
    }]);
    let real = text(&m_ask.dir.join("jarvis-assistant"));
    let (card, _, reviewed) = m_ask
        .review(Machine::call(
            "jarvis.system",
            "system.open_folder",
            serde_json::json!({ "path": text(&m_ask.dir.join("Jarvis assistant")) }),
        ))
        .await;
    let planned = &card.expect("a card").calls[0];
    assert_eq!(planned.always, AlwaysOffer::Never);
    assert_eq!(planned.call.arguments["path"], real);
    assert_eq!(planned.summary, format!("Ouvrir {real}"));
    assert_eq!(reviewed.verdict, Verdict::UserRefused);

    let m_deny = machine(vec![PermissionRule {
        tool: "system.open_folder".to_owned(),
        effect: Decision::Deny,
    }]);
    let (card, _, denied) = m_deny
        .review(Machine::call(
            "jarvis.system",
            "system.open_folder",
            serde_json::json!({ "path": text(&m_deny.dir.join("Jarvis assistant")) }),
        ))
        .await;
    assert!(card.is_none());
    assert!(matches!(denied.verdict, Verdict::Refuse { .. }));

    // Opening a dictated parent of a protected folder is still asked (not shallow).
    let m_parent = machine(Vec::new());
    let (card, _, reviewed) = m_parent
        .review(Machine::call(
            "jarvis.system",
            "system.open_folder",
            serde_json::json!({ "path": text(&m_parent.dir.join("mon bureau")) }),
        ))
        .await;
    let planned = &card.expect("a card").calls[0];
    assert_eq!(planned.reason, Some(PermissionReason::ProtectedFolder));
    assert_eq!(planned.always, AlwaysOffer::Never);
    assert_eq!(
        planned.call.arguments["path"],
        text(&m_parent.dir.join("mon-bureau"))
    );
    assert_eq!(reviewed.verdict, Verdict::UserRefused);
}
