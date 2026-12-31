//! What the permission gate tests share: a resolver and a store
//! that stand in for the file system, the settings, and the agent loop with
//! the gate and fake tools.

use std::io;
use std::sync::Arc;

use parking_lot::Mutex;
use std::time::Duration;

use jarvis_core::{AgentLoop, EventBus, OwnFolders, PathLookup, PathResolver, PermissionGate};
use jarvis_protocol::mock::MockChatModel;
use jarvis_protocol::{
    Command, CommandOutcome, Decision, Engine, Event, EventEnvelope, Localized, PermissionRule,
    PermissionSettings, PermissionStore, PluginEngineSpec, PluginId, StoreError, ToolAsk,
    ToolEffect, ToolLabel, ToolPlan, ToolPolicy, UserDecision,
};
use tokio::sync::broadcast::Receiver;

use crate::support::fakes::{self, FakeTools, returns};

/// A read that asks nothing by default.
pub(crate) const READ_EFFECT: ToolEffect = ToolEffect {
    changes: false,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

/// A local change that asks nothing by default.
pub(crate) const CHANGE_EFFECT: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

/// A deletion that asks by default.
pub(crate) const DELETE_EFFECT: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: false,
    ask: ToolAsk::Default,
};

/// The Jarvis data folder of the tests.
pub(crate) const DATA: &str = "/data/jarvis";

/// The Jarvis models folder of the tests.
pub(crate) const MODELS: &str = "/data/jarvis/models";

/// The Jarvis installation folder of the tests.
pub(crate) const INSTALLATION: &str = "/apps/jarvis";

/// A link to the filled folder `/real/a/full`.
pub(crate) const SHORTCUT: &str = "/real/shortcut";

/// Resolves an absolute path to itself, `/link` standing for `/real`;
/// refuses a relative one.
#[derive(Debug)]
pub(crate) struct Paths;

impl PathResolver for Paths {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> io::Result<String> {
        if !path.starts_with('/') {
            return Err(io::Error::other("relative path"));
        }
        if path == SHORTCUT {
            return Ok("/real/a/full".to_owned());
        }
        Ok(path.replacen("/link", "/real", 1))
    }

    /// A folder called `full` holds something; `unreadable` cannot be read,
    /// and a link to a filled folder is refused.
    fn holds_entries(&self, path: &str) -> io::Result<bool> {
        if path == SHORTCUT {
            return Err(io::Error::other("a link to another folder"));
        }
        if path.ends_with("/unreadable") {
            return Err(io::Error::other("access denied"));
        }
        Ok(path.ends_with("/full"))
    }
}

/// Records what the gate saves.
#[derive(Debug, Default)]
pub(crate) struct Saved(pub(crate) Mutex<Vec<PermissionSettings>>);

impl PermissionStore for Saved {
    fn save(&self, settings: &PermissionSettings) -> Result<(), StoreError> {
        self.0.lock().push(settings.clone());
        Ok(())
    }
}

/// The settings with no rule: each tool keeps its default permission, and
/// `/real/secret` is protected.
pub(crate) fn settings() -> PermissionSettings {
    with_rules(Vec::new())
}

/// [`settings`] with `rules`.
pub(crate) fn with_rules(rules: Vec<PermissionRule>) -> PermissionSettings {
    PermissionSettings {
        revision: 0,
        rules,
        protected_folders: vec!["/real/secret".to_owned()],
        forbidden_folders: Vec::new(),
        folder_deletion: false,
    }
}

/// A rule on the whole `tool`: its permission, as « Fonctions » sets it
/// (ADR-0084).
pub(crate) fn whole(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        effect,
    }
}

/// [`settings`] with each of `tools` set to « Toujours ».
pub(crate) fn allowing(tools: &[&str]) -> PermissionSettings {
    with_rules(
        tools
            .iter()
            .map(|tool| whole(tool, Decision::Allow))
            .collect(),
    )
}

/// [`settings`] with each of `tools` set to « Demander ».
pub(crate) fn asking(tools: &[&str]) -> PermissionSettings {
    with_rules(
        tools
            .iter()
            .map(|tool| whole(tool, Decision::Ask))
            .collect(),
    )
}

/// `files.delete` asks for confirmation; `files.read` only reads.
pub(crate) fn policies() -> Vec<ToolPolicy> {
    vec![
        ToolPolicy {
            name: "files.delete".to_owned(),
            effect: ToolEffect {
                changes: true,
                reversible: false,
                leaves: false,
                ask: ToolAsk::Default,
            },
            confirm_when: None,
            shallow: false,
            summary: Some(Localized::en_fr("Delete {/path}", "Supprimer {/path}")),
            paths: vec!["/path".to_owned()],
            path_lookup: None,
            ids: Vec::new(),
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
        },
        ToolPolicy {
            name: "files.read".to_owned(),
            effect: ToolEffect {
                changes: false,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Never,
            },
            confirm_when: None,
            shallow: false,
            summary: Some(Localized::en_fr("Read {/path}", "Lire {/path}")),
            paths: vec!["/path".to_owned()],
            path_lookup: None,
            ids: Vec::new(),
            always_allow_by: None,
            content_by: None,
            // A file holds text the user may not have written.
            untrusted_output: true,
            hears_request: false,
            mail: None,
            opens: Vec::new(),
            slow: None,
            receipt: None,
            suggestion: None,
            label: Some(ToolLabel::en_fr("Read a file", "Lire un fichier")),
            card: Vec::new(),
        },
    ]
}

pub(crate) struct Setup {
    pub(crate) engine: Arc<AgentLoop>,
    pub(crate) gate: PermissionGate,
    pub(crate) tools: Arc<FakeTools>,
    pub(crate) model: Arc<MockChatModel>,
    pub(crate) saved: Arc<Saved>,
    pub(crate) events: Receiver<EventEnvelope>,
}

/// The loop with `answers`, the gate on `settings`, and `jarvis.files`
/// enabled.
pub(crate) async fn setup(answers: Vec<fakes::Answer>, settings: PermissionSettings) -> Setup {
    setup_with(answers, settings).await
}

/// [`setup`] with the gate started on `settings`, as read from
/// `permissions.toml`.
pub(crate) async fn setup_with(answers: Vec<fakes::Answer>, settings: PermissionSettings) -> Setup {
    setup_resolving(answers, settings, Arc::new(Paths)).await
}

/// [`setup_with`] with `resolver` in place of [`Paths`], to see what the gate
/// does when the file system answers otherwise.
pub(crate) async fn setup_resolving(
    answers: Vec<fakes::Answer>,
    settings: PermissionSettings,
    resolver: Arc<dyn PathResolver>,
) -> Setup {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let saved = Arc::new(Saved::default());
    let gate = PermissionGate::new(
        bus,
        resolver,
        saved.clone(),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[INSTALLATION],
        },
        settings,
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.delete", returns("deleted")),
        ("jarvis.files", "files.read", returns("text")),
        // Announced by the server, left out of the manifest.
        ("jarvis.files", "files.wipe", returns("wiped")),
    ]);
    let engine = Arc::new(AgentLoop::new(
        model.clone(),
        tools.clone(),
        Arc::new(gate.clone()),
    ));
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.files"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: policies(),
        })
        .await
        .unwrap();
    Setup {
        engine,
        gate,
        tools,
        model,
        saved,
        events,
    }
}

/// The plan of the next card, within 5 s.
pub(crate) async fn next_card(events: &mut Receiver<EventEnvelope>) -> ToolPlan {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Event::PermissionRequest { request } = events.recv().await.unwrap().event {
                return request.plan;
            }
        }
    })
    .await
    .expect("no card")
}

pub(crate) fn ran(tools: &FakeTools) -> Vec<String> {
    tools
        .calls
        .lock()
        .iter()
        .map(|call| call.arguments["path"].as_str().unwrap().to_owned())
        .collect()
}

pub(crate) async fn decide(
    gate: &PermissionGate,
    plan: &ToolPlan,
    decision: UserDecision,
    rejected: Vec<jarvis_protocol::ToolCallId>,
) -> CommandOutcome {
    gate.try_handle(Command::PermissionDecide {
        plan_id: plan.id.clone(),
        decision,
        rejected,
    })
    .await
    .unwrap()
}
