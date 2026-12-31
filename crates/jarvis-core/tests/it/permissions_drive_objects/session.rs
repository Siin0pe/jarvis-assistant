//! Fake MCP session of a connection and gate wiring for
//! `permissions_drive_objects.rs`. What the real sessions refuse and word is
//! tested in `jarvis-plugins`; this one says just enough to show what the
//! gate does with it.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_core::{
    EventBus, ObjectReader, OwnFolders, PermissionGate, PlanFacts, PlanGate, Reviewed,
    ToolRegistry, Verdict,
};
use jarvis_protocol::{
    CallCard, CallObject, CallRefusal, CardDetail, CatalogueId, Lang, MailUse, McpSession,
    ObjectKind, ObjectTool, PermissionSettings, PluginId, Prepared, ProcessExit, ToolAsk, ToolCall,
    ToolCallId, ToolContent, ToolEffect, ToolOutcome, ToolPolicy, ToolResult, ToolSpec, TurnId,
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::support::mcp;
use crate::support::permissions::{DATA, INSTALLATION, MODELS, Paths, Saved};

pub(crate) const LOOKUP_TOOLS: &[&str] = &["copy_file", "update_file", "share_file", "trash_file"];
pub(crate) const DRIVE_TOOLS: &[&str] = &[
    "search_files",
    "list_recent_files",
    "get_file_metadata",
    "read_file_content",
    "create_file",
    "copy_file",
    "update_file",
    "share_file",
    "trash_file",
];

#[derive(Clone)]
pub(crate) enum LookupMode {
    Named(String),
    Unknown,
    Unneeded,
    Hold {
        reached: Arc<Notify>,
        token: Arc<Mutex<Option<CancellationToken>>>,
    },
}

struct HoldPrepare {
    reached: Arc<Notify>,
    token: Arc<Mutex<Option<CancellationToken>>>,
}

pub(crate) struct DriveSession {
    tools: Vec<ToolSpec>,
    mode: LookupMode,
    pub(crate) lookups: Arc<AtomicUsize>,
    pub(crate) file_content: String,
    lookup_tools: &'static [&'static str],
    reader: ObjectTool,
    refuses: fn(&ToolCall) -> Option<CallRefusal>,
    prepare: fn(&ToolCall, Option<&str>) -> Option<Prepared>,
    hold_prepare: Option<HoldPrepare>,
}

fn no_prepare(_call: &ToolCall, _object: Option<&str>) -> Option<Prepared> {
    None
}

impl DriveSession {
    pub(crate) fn new(
        tools: &[&str],
        mode: LookupMode,
        lookup_tools: &'static [&'static str],
    ) -> Self {
        let tools = tools
            .iter()
            .map(|&name| ToolSpec {
                name: name.to_owned(),
                description: "a tool".to_owned(),
                input_schema: json!({ "type": "object" }),
            })
            .collect();
        Self {
            tools,
            mode,
            lookups: Arc::new(AtomicUsize::new(0)),
            file_content: String::new(),
            lookup_tools,
            reader: ObjectTool {
                name: "get_file_metadata".to_owned(),
                kind: ObjectKind::File,
            },
            refuses: |_| None,
            prepare: no_prepare,
            hold_prepare: None,
        }
    }

    /// Names its objects through `reader` rather than Drive's lookup tool.
    pub(crate) fn read_by(mut self, name: &'static str, kind: ObjectKind) -> Self {
        self.reader = ObjectTool {
            name: name.to_owned(),
            kind,
        };
        self
    }

    /// Refuses what `refuses` gives a refusal for.
    pub(crate) fn refusing(mut self, refuses: fn(&ToolCall) -> Option<CallRefusal>) -> Self {
        self.refuses = refuses;
        self
    }

    /// Prepares a card, refusal or lookup as a `prepareCards` plugin does.
    pub(crate) fn preparing(
        mut self,
        prepare: fn(&ToolCall, Option<&str>) -> Option<Prepared>,
    ) -> Self {
        self.prepare = prepare;
        self
    }

    /// Holds `prepare` until its token is cancelled.
    pub(crate) fn holding_prepare(
        mut self,
        reached: Arc<Notify>,
        token: Arc<Mutex<Option<CancellationToken>>>,
    ) -> Self {
        self.hold_prepare = Some(HoldPrepare { reached, token });
        self
    }
}

#[async_trait]
impl McpSession for DriveSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    fn object_tool(&self, call: &ToolCall) -> Option<ObjectTool> {
        self.lookup_tools
            .contains(&call.tool.as_str())
            .then(|| self.reader.clone())
    }

    fn refusal(&self, call: &ToolCall) -> Option<CallRefusal> {
        (self.refuses)(call)
    }

    /// Names the object it was given; `create_file` leaves its detail to
    /// the gate.
    fn card(&self, call: &ToolCall, object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        if call.tool == "create_file" {
            return Some(CallCard {
                title: format!("{}, en entier", call.tool),
                detail: CardDetail::EveryArgument,
            });
        }
        object.map(|name| CallCard {
            title: format!("{} « {name} »", call.tool),
            detail: CardDetail::Text("détail".to_owned()),
        })
    }

    async fn prepare(
        &self,
        call: &ToolCall,
        object: Option<&str>,
        _lang: Lang,
        cancel: CancellationToken,
    ) -> Option<Prepared> {
        if let Some(HoldPrepare { reached, token }) = &self.hold_prepare {
            *token.lock() = Some(cancel.clone());
            reached.notify_one();
            cancel.cancelled().await;
            return Some(Prepared {
                refusal: Some(CallRefusal::Always(
                    "the action's card could not be prepared, so it was refused".to_owned(),
                )),
                card: None,
                lookup: None,
            });
        }
        (self.prepare)(call, object)
    }

    async fn object(
        &self,
        _turn_id: &TurnId,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> CallObject {
        if !self.lookup_tools.contains(&call.tool.as_str()) {
            return CallObject::Unneeded;
        }
        self.lookups.fetch_add(1, Ordering::SeqCst);
        match &self.mode {
            LookupMode::Named(name) => CallObject::Named(name.clone()),
            LookupMode::Unknown => CallObject::Unknown,
            LookupMode::Unneeded => CallObject::Unneeded,
            LookupMode::Hold { reached, token } => {
                *token.lock() = Some(cancel.clone());
                reached.notify_one();
                cancel.cancelled().await;
                CallObject::Unknown
            }
        }
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        let text = if call.tool == "read_file_content" && !self.file_content.is_empty() {
            self.file_content.clone()
        } else {
            format!("ran {}", call.tool)
        };
        ToolResult {
            call_id: call.id.clone(),
            content: vec![ToolContent::Text { text }],
            outcome: ToolOutcome::Done,
            undo: None,
            receipt: None,
            awaits: None,
            answer: None,
            names: None,
        }
    }

    async fn stopped(&self) -> ProcessExit {
        std::future::pending().await
    }

    async fn stop(&self) {}
}

pub(crate) fn policy(tool: &str) -> ToolPolicy {
    let online = ToolEffect {
        changes: true,
        reversible: true,
        leaves: true,
        ask: ToolAsk::Default,
    };
    let each_time = ToolEffect {
        changes: true,
        reversible: false,
        leaves: true,
        ask: ToolAsk::EachTime,
    };
    let lower = tool.to_lowercase();
    let irreversible = [
        "send", "reply", "forward", "delete", "share", "trash", "clear", "formula", "replace",
    ]
    .iter()
    .any(|word| lower.contains(word));
    let known = jarvis_protocol::mock::known_services();
    let service = match tool {
        "send_message" | "forward" | "create_draft" => Some("gmail"),
        _ => None,
    };
    let declared = service
        .and_then(|id| known.service(&CatalogueId::new(id)))
        .and_then(|server| server.tool(tool));
    let fallback = if matches!(tool, "send_message" | "forward") || irreversible {
        each_time
    } else {
        online
    };
    let effect = declared.map_or(fallback, |declared| declared.effect);
    let mail = if ["send", "reply", "forward"]
        .iter()
        .any(|word| lower.contains(word))
    {
        Some(MailUse::Sends)
    } else if ["create_draft", "update_draft"]
        .iter()
        .any(|word| lower.contains(word))
    {
        Some(MailUse::Drafts)
    } else {
        None
    };
    ToolPolicy {
        ids: Vec::new(),
        name: tool.to_owned(),
        effect,
        confirm_when: None,
        shallow: false,
        summary: None,
        label: declared.and_then(|declared| declared.label.clone()),
        paths: Vec::new(),
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: true,
        hears_request: false,
        mail,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        card: declared.map_or_default(|declared| declared.card.clone()),
    }
}

pub(crate) fn call(plugin: &str, id: &str, tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(id),
        plugin_id: PluginId::new(plugin),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

pub(crate) async fn review_many(
    gate: &PermissionGate,
    tool_calls: Vec<ToolCall>,
    cancel: &CancellationToken,
) -> Vec<Reviewed> {
    let (named, settings, off) = (HashMap::new(), HashMap::new(), HashMap::new());
    let facts = PlanFacts {
        lang: Lang::Fr,
        untrusted_sources: &[],
        settings_now: &settings,
        plugins_off: &off,
        named: &named,
        earlier_ids: &[],
        found: &[],
    };
    gate.review(&TurnId::new("t1"), tool_calls, &facts, cancel)
        .await
}

pub(crate) async fn review_one(
    gate: &PermissionGate,
    tool_call: ToolCall,
    cancel: &CancellationToken,
) -> Verdict {
    review_many(gate, vec![tool_call], cancel)
        .await
        .pop()
        .expect("one verdict")
        .verdict
}

pub(crate) async fn wired_gate(
    settings: PermissionSettings,
    session: DriveSession,
    owner: &str,
) -> (
    PermissionGate,
    Arc<ToolRegistry>,
    tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    Arc<Saved>,
) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let saved = Arc::new(Saved::default());
    let registry = Arc::new(ToolRegistry::new(mcp::FakeLauncher::with(&[])));
    let policies: Vec<ToolPolicy> = session.tools().iter().map(|s| policy(&s.name)).collect();
    let gate = PermissionGate::new(
        bus,
        Arc::new(Paths),
        saved.clone(),
        OwnFolders {
            data: DATA,
            models: MODELS,
            installation: &[INSTALLATION],
        },
        settings,
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap()
    .with_objects(Arc::clone(&registry) as Arc<dyn ObjectReader>);
    let owner = PluginId::new(owner);
    gate.register(&owner, policies);
    jarvis_core::ToolExecutor::attach(registry.as_ref(), &owner, Box::new(session))
        .await
        .unwrap();
    (gate, registry, events, saved)
}
