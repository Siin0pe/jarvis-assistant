//! The gate with the real resolver, on the parents of the guarded folders
//! (ADR-0240): deleting or moving one takes the folder along. The
//! installation folder is refused like the data folder (ADR-0240).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_core::{EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate, Reviewed, Verdict};
use jarvis_protocol::{
    AlwaysOffer, Command, Event, Lang, PermissionReason, PermissionSettings, PluginId, ToolAsk,
    ToolCall, ToolCallId, ToolEffect, ToolPlan, ToolPolicy, TurnId, UserDecision,
};
use tokio_util::sync::CancellationToken;

use super::SystemPaths;
use super::tests::NoStore;

/// `app/data` is Jarvis's, `programs/jarvis` its installation, `work/vault`
/// forbidden, `home/.ssh` protected; `session/.bashrc` and
/// `documents/PowerShell`, not created, run by themselves.
pub(crate) struct Machine {
    _temp: tempfile::TempDir,
    pub(crate) dir: PathBuf,
    bus: EventBus,
    gate: PermissionGate,
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

fn policy(name: &str, effect: ToolEffect, shallow: bool) -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: name.to_owned(),
        effect,
        confirm_when: None,
        shallow,
        summary: None,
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

/// A gate whose tools ask nothing by default: none has a reason to confirm.
pub(super) fn machine() -> Machine {
    let temp = tempfile::tempdir().unwrap();
    let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
    for folder in [
        "app/data",
        "apps/Jarvis/models",
        "programs/jarvis/plugins/files",
        "work/vault",
        "home/.ssh",
        "music",
        "documents",
    ] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let bus = EventBus::new();
    let gate = PermissionGate::new(
        bus.clone(),
        Arc::new(SystemPaths),
        Arc::new(NoStore),
        OwnFolders {
            data: &text(&dir.join("app").join("data")),
            models: &text(&dir.join("apps").join("Jarvis").join("models")),
            installation: &[&text(&dir.join("programs").join("jarvis"))],
        },
        PermissionSettings {
            revision: 0,
            rules: Vec::new(),
            protected_folders: vec![text(&dir.join("home").join(".ssh"))],
            forbidden_folders: vec![text(&dir.join("work").join("vault"))],
            folder_deletion: false,
        },
        Arc::new(jarvis_plugins::known_services()),
    )
    .unwrap()
    .with_startup(&[
        text(&dir.join("session").join(".bashrc")),
        text(&dir.join("documents").join("PowerShell")),
    ]);
    Machine::of(temp, dir, bus, gate)
}

impl Machine {
    /// A machine on `gate`, which publishes its cards on `bus`, with the
    /// tools the tests call.
    pub(crate) fn of(
        temp: tempfile::TempDir,
        dir: PathBuf,
        bus: EventBus,
        gate: PermissionGate,
    ) -> Self {
        gate.register(
            &PluginId::new("jarvis.files"),
            vec![
                policy(
                    "files.delete",
                    ToolEffect {
                        changes: true,
                        reversible: true,
                        leaves: false,
                        ask: ToolAsk::Never,
                    },
                    false,
                ),
                policy(
                    "files.list",
                    ToolEffect {
                        changes: false,
                        reversible: true,
                        leaves: false,
                        ask: ToolAsk::Never,
                    },
                    true,
                ),
                // A read that may walk the tree below its folder.
                policy(
                    "files.tree",
                    ToolEffect {
                        changes: false,
                        reversible: true,
                        leaves: false,
                        ask: ToolAsk::Never,
                    },
                    false,
                ),
            ],
        );
        Self {
            _temp: temp,
            dir,
            bus,
            gate,
        }
    }

    /// Reviews `tool` on `path`, denying a card if one is shown.
    pub(crate) async fn review(&self, tool: &str, path: &Path) -> (Option<ToolPlan>, Reviewed) {
        let call = ToolCall {
            id: ToolCallId::new("call"),
            plugin_id: PluginId::new("jarvis.files"),
            tool: tool.to_owned(),
            arguments: serde_json::json!({ "path": text(path) }),
            decision: None,
            summary: None,
            label: None,
        };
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
        let mut reviewed = loop {
            tokio::select! {
                reviewed = &mut review => break reviewed.unwrap(),
                event = events.recv() => {
                    if let Event::PermissionRequest { request } = event.unwrap().event {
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
                }
            }
        };
        (card, reviewed.remove(0))
    }

    /// The parent folder spelled as it is (and in another case on a system
    /// that ignores case), through `..`, and through a link.
    fn spellings(&self, parent: &str) -> Vec<PathBuf> {
        let mut spellings = vec![
            self.dir.join(parent),
            self.dir.join("music").join("..").join(parent),
        ];
        #[cfg(any(windows, target_os = "macos"))]
        spellings.push(self.dir.join(parent.to_uppercase()));
        #[cfg(unix)]
        {
            let link = self.dir.join(format!("link-to-{parent}"));
            std::os::unix::fs::symlink(self.dir.join(parent), &link).unwrap();
            spellings.push(link);
        }
        spellings
    }
}

fn refusal(reviewed: &Reviewed) -> &str {
    match &reviewed.verdict {
        Verdict::Refuse { reason } => reason,
        verdict @ (Verdict::Allow | Verdict::UserRefused) => panic!("no rule refused: {verdict:?}"),
    }
}

#[tokio::test]
async fn deleting_a_parent_of_the_data_or_a_forbidden_folder_is_refused() {
    let machine = machine();
    for (parent, why) in [
        ("app", "holds Jarvis's data folder"),
        ("work", "holds a folder the user forbids"),
    ] {
        for path in machine.spellings(parent) {
            let (card, reviewed) = machine.review("files.delete", &path).await;
            assert!(card.is_none(), "{path:?} {card:?}");
            assert!(refusal(&reviewed).contains(why), "{path:?} {reviewed:?}");
        }
    }
}

#[tokio::test]
async fn a_plugin_manifest_of_the_installation_is_refused_however_it_is_spelled() {
    // Whoever writes a manifest chooses what runs without a card at the next
    // start (ADR-0237): refused like the data folder, never asked.
    let machine = machine();
    // One spelling list: on Unix it makes a link, once.
    for programs in machine.spellings("programs") {
        let manifest = programs
            .join("jarvis")
            .join("plugins")
            .join("files")
            .join("jarvis-plugin.toml");
        for tool in ["files.delete", "files.tree"] {
            let (card, reviewed) = machine.review(tool, &manifest).await;
            assert!(card.is_none(), "{manifest:?} {card:?}");
            assert!(
                refusal(&reviewed).contains("is in Jarvis's installation folder"),
                "{manifest:?} {reviewed:?}"
            );
        }
        let (card, reviewed) = machine.review("files.delete", &programs).await;
        assert!(card.is_none(), "{programs:?} {card:?}");
        assert!(
            refusal(&reviewed).contains("holds Jarvis's installation folder"),
            "{programs:?} {reviewed:?}"
        );
    }
}

#[tokio::test]
async fn deleting_a_parent_of_a_protected_folder_is_asked_with_no_always() {
    let machine = machine();
    for path in machine.spellings("home") {
        let (card, reviewed) = machine.review("files.delete", &path).await;
        let call = &card.expect("a card").calls[0];
        assert_eq!(
            call.reason,
            Some(PermissionReason::ProtectedFolder),
            "{path:?}"
        );
        assert_eq!(call.always, AlwaysOffer::Never, "{path:?}");
        assert_eq!(reviewed.verdict, Verdict::UserRefused, "{path:?}");
    }
}

#[tokio::test]
async fn listing_a_parent_and_deleting_an_unrelated_folder_run() {
    let machine = machine();
    let unrelated = ("files.delete", "music");
    for (tool, folder) in [
        ("files.list", "app"),
        ("files.list", "work"),
        ("files.list", "home"),
        unrelated,
    ] {
        let (card, reviewed) = machine.review(tool, &machine.dir.join(folder)).await;
        assert!(card.is_none(), "{folder} {card:?}");
        assert_eq!(reviewed.verdict, Verdict::Allow, "{folder}");
    }
}

#[tokio::test]
async fn a_read_that_may_walk_a_parent_is_refused_or_asked_like_a_deletion() {
    let machine = machine();
    for (parent, why) in [
        ("app", "holds Jarvis's data folder"),
        ("work", "holds a folder the user forbids"),
    ] {
        for path in machine.spellings(parent) {
            let (card, reviewed) = machine.review("files.tree", &path).await;
            assert!(card.is_none(), "{path:?} {card:?}");
            assert!(refusal(&reviewed).contains(why), "{path:?} {reviewed:?}");
        }
    }
    for path in machine.spellings("home") {
        let (card, reviewed) = machine.review("files.tree", &path).await;
        let call = &card.expect("a card").calls[0];
        assert_eq!(
            call.reason,
            Some(PermissionReason::ProtectedFolder),
            "{path:?}"
        );
        assert_eq!(call.always, AlwaysOffer::Never, "{path:?}");
        assert_eq!(reviewed.verdict, Verdict::UserRefused, "{path:?}");
    }
    let (card, reviewed) = machine
        .review("files.tree", &machine.dir.join("music"))
        .await;
    assert!(card.is_none(), "{card:?}");
    assert_eq!(reviewed.verdict, Verdict::Allow);
}

#[tokio::test]
async fn the_card_of_a_deleted_parent_says_which_protected_folder_goes_with_it() {
    let machine = machine();
    let (card, _) = machine
        .review("files.delete", &machine.dir.join("home"))
        .await;
    let call = &card.expect("a card").calls[0];
    let ssh = text(&machine.dir.join("home").join(".ssh"));
    assert!(
        call.summary
            .ends_with(&format!("(contient le dossier protégé {ssh})")),
        "{}",
        call.summary
    );
}
