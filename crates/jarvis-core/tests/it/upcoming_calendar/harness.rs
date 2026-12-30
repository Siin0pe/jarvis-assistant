//! Harness for the calendar upcoming integration tests: wires the real
//! [`PermissionGate`], [`ToolRegistry`], [`AgentLoop`], [`ConnectionHost`],
//! [`PluginHost`], [`Upcoming`] and [`UpcomingWatch`] over an in-memory fake
//! calendar MCP server and an injected clock.

#![expect(
    clippy::expect_used,
    reason = "test harness helpers assert setup invariants"
)]

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{
    AgentLoop, BuiltinPlugin, Clock, ConnectionHost, EventBus, OwnFolders, PathLookup,
    PathResolver, PermissionGate, PlanFacts, PlanGate, PluginHost, Reviewed, ToolRegistry,
    UpcomingReader, UpcomingWatch,
};
use jarvis_protocol::mock::{MockChatModel, known_services};
use jarvis_protocol::{
    CallCard, CallRefusal, Command, CommandOutcome, ConnectError, Connection, ConnectionId,
    ConnectionMetadata, ConnectionState, ConnectionStore, ConnectionText, ConnectionUrl, Decision,
    Engine, Event, EventEnvelope, Lang, Localized, McpConnector, McpLauncher, McpServerSpec,
    McpSession, NextEventRequest, NoticeSender, PLUGIN_API, PermissionRule, PermissionSettings,
    PermissionStore, PluginEngineSpec, PluginId, PluginManifest, PluginMeta, PluginNoticeMessage,
    PluginPermission, PluginStore, PluginUpcoming, ProcessExit, RecordedSettings, SecretValues,
    ServerHost, SettingDecl, SettingValue, StoreError, Timestamp, ToolCall, ToolCallId,
    ToolOutcome, ToolResult, ToolSpec, TurnId, UpcomingItem,
};
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::{Notify, broadcast};
use tokio_util::sync::CancellationToken;

/// Initial wall clock in milliseconds (`2026-12-25T10:00:00Z`).
pub(crate) const NOW_MS: u64 = 1_798_192_800_000;

/// One hour in milliseconds.
pub(crate) const HOUR_MS: u64 = 60 * 60 * 1_000;

/// Timeout for test event waits.
pub(crate) const WAIT: Duration = Duration::from_secs(5);

/// Test clock whose instant is stepped by the test.
#[derive(Debug)]
pub(crate) struct ManualClock(AtomicU64);

impl ManualClock {
    pub(crate) fn new(ms: u64) -> Self {
        Self(AtomicU64::new(ms))
    }

    pub(crate) fn set(&self, ms: u64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Timestamp {
        Timestamp::new(self.0.load(Ordering::SeqCst))
    }
}

#[derive(Debug)]
struct FakePaths;

impl PathResolver for FakePaths {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> io::Result<String> {
        Ok(path.to_owned())
    }

    fn holds_entries(&self, _path: &str) -> std::io::Result<bool> {
        Ok(false)
    }
}

#[derive(Debug, Default)]
struct MemoryPermissionStore;

impl PermissionStore for MemoryPermissionStore {
    fn save(&self, _settings: &PermissionSettings) -> Result<(), StoreError> {
        Ok(())
    }
}

#[derive(Default)]
struct MemoryPluginStore;

impl PluginStore for MemoryPluginStore {
    fn save_enabled(&self, _plugin_id: &PluginId, _enabled: bool) -> Result<(), StoreError> {
        Ok(())
    }

    fn settings(
        &self,
        _plugin_id: &PluginId,
        _decls: &[SettingDecl],
        _secrets: SecretValues,
    ) -> Result<RecordedSettings, StoreError> {
        Ok(RecordedSettings::default())
    }

    fn save_settings(
        &self,
        _plugin_id: &PluginId,
        _decls: &[SettingDecl],
        _values: &BTreeMap<String, Option<SettingValue>>,
    ) -> Result<(), StoreError> {
        Ok(())
    }
}

#[derive(Default)]
struct MemoryConnectionStore;

impl ConnectionStore for MemoryConnectionStore {
    fn connections(&self) -> Result<Vec<Connection>, StoreError> {
        Ok(Vec::new())
    }

    fn save_connection(&self, _connection: &Connection) -> Result<(), StoreError> {
        Ok(())
    }

    fn remove_connection(&self, _id: &ConnectionId) -> Result<(), StoreError> {
        Ok(())
    }
}

/// Shared controls for the fake Google Agenda session.
#[derive(Default)]
pub(crate) struct CalendarControl {
    /// Item returned by `next_event`.
    pub(crate) next: Mutex<Option<UpcomingItem>>,
    /// Number of `next_event` calls reached.
    pub(crate) reads: AtomicUsize,
    /// Makes the next `next_event` call panic.
    pub(crate) panic_next: AtomicBool,
    /// Optional gate to hold a `next_event` call open mid-flight.
    pub(crate) hold: Mutex<Option<(Arc<Notify>, Arc<Notify>)>>,
}

impl CalendarControl {
    pub(crate) fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    pub(crate) fn set_next(&self, item: Option<UpcomingItem>) {
        *self.next.lock() = item;
    }

    pub(crate) fn hold_next(&self) -> (Arc<Notify>, Arc<Notify>) {
        let pair = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        *self.hold.lock() = Some((Arc::clone(&pair.0), Arc::clone(&pair.1)));
        pair
    }
}

/// Fake MCP session acting like Google Agenda (`list_events` + `create_event`).
pub(crate) struct CalendarSession {
    tools: Vec<ToolSpec>,
    control: Arc<CalendarControl>,
    gone: CancellationToken,
}

impl CalendarSession {
    pub(crate) fn new(control: Arc<CalendarControl>) -> Self {
        Self {
            tools: vec![
                ToolSpec {
                    name: "list_events".to_owned(),
                    description: "Lists calendar events.".to_owned(),
                    input_schema: json!({ "type": "object" }),
                },
                ToolSpec {
                    name: "create_event".to_owned(),
                    description: "Creates a calendar event.".to_owned(),
                    input_schema: json!({ "type": "object" }),
                },
            ],
            control,
            gone: CancellationToken::new(),
        }
    }
}

#[async_trait]
impl McpSession for CalendarSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    fn next_event_request(&self) -> Option<NextEventRequest> {
        Some(NextEventRequest {
            tool: "list_events",
            arguments: json!({ "orderBy": "startTime" }),
        })
    }

    async fn next_event(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<UpcomingItem> {
        if call.tool != "list_events" || cancel.is_cancelled() {
            return None;
        }
        self.control.reads.fetch_add(1, Ordering::SeqCst);
        assert!(
            !self.control.panic_next.swap(false, Ordering::SeqCst),
            "the fake calendar read panics on request"
        );
        let held = self.control.hold.lock().take();
        if let Some((started, release)) = held {
            started.notify_one();
            tokio::select! {
                biased;
                () = cancel.cancelled() => return None,
                () = release.notified() => {}
            }
        }
        self.control
            .next
            .lock()
            .clone()
            .filter(|item| item.at_ms > now)
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        ToolResult {
            call_id: call.id.clone(),
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            awaits: None,
            receipt: None,
            answer: None,
            names: None,
        }
    }

    async fn stopped(&self) -> ProcessExit {
        self.gone.cancelled().await;
        ProcessExit {
            status: "closed".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.gone.cancel();
    }
}

struct CalendarConnector {
    control: Arc<CalendarControl>,
}

#[async_trait]
impl McpConnector for CalendarConnector {
    fn can_sign_in(&self, _url: &ConnectionUrl) -> bool {
        true
    }

    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        Ok(ConnectionMetadata {
            url: url.clone(),
            authorization: None,
        })
    }

    async fn connect(&self, _connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        Ok(Box::new(CalendarSession::new(Arc::clone(&self.control))))
    }

    async fn authorize(&self, _connection: &Connection, _lang: Lang) -> Result<(), ConnectError> {
        Ok(())
    }

    async fn forget(&self, _connection: &Connection) -> Result<(), ConnectError> {
        Ok(())
    }
}

/// Minimal plugin launcher for `jarvis.reminders` so reminder notifications can
/// be pushed into the shared [`Upcoming`] board.
#[derive(Default)]
struct RemindersLauncher {
    notices: Mutex<Option<NoticeSender>>,
}

struct IdleSession(CancellationToken);

#[async_trait]
impl McpSession for IdleSession {
    fn tools(&self) -> &[ToolSpec] {
        &[]
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        ToolResult {
            call_id: call.id.clone(),
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            awaits: None,
            receipt: None,
            answer: None,
            names: None,
        }
    }

    async fn stopped(&self) -> ProcessExit {
        self.0.cancelled().await;
        ProcessExit {
            status: "stopped".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.0.cancel();
    }
}

#[async_trait]
impl McpLauncher for RemindersLauncher {
    async fn start(
        &self,
        _plugin_id: &PluginId,
        _server: &McpServerSpec,
        notices: NoticeSender,
    ) -> Result<Box<dyn McpSession>, jarvis_protocol::EngineError> {
        *self.notices.lock() = Some(notices);
        Ok(Box::new(IdleSession(CancellationToken::new())))
    }
}

fn reminders_plugin() -> BuiltinPlugin {
    let id = PluginId::new("jarvis.reminders");
    BuiltinPlugin {
        manifest: PluginManifest {
            plugin: PluginMeta {
                id: id.clone(),
                name: Localized::new("Rappels"),
                description: Localized::new(""),
                version: "0.1.0".to_owned(),
                api: PLUGIN_API.to_owned(),
                default_enabled: true,
                permissions: vec![PluginPermission::Notify],
                hosts: Vec::new(),
                requires: Vec::new(),
                icon: None,
            },
            engine: None,
            front: None,
            interface: None,
            settings: Vec::new(),
        },
        engine: Some(PluginEngineSpec {
            plugin_id: id,
            servers: vec![McpServerSpec {
                name: "reminders".to_owned(),
                command: "reminders".to_owned(),
                args: Vec::new(),
                env: Vec::new(),
            }],
            skills: Vec::new(),
            tools: Vec::new(),
        }),
        enabled: true,
    }
}

pub(crate) fn calendar_connection() -> Connection {
    Connection::Online {
        id: ConnectionId::new("agenda-1"),
        name: ConnectionText::new("Google Agenda").expect("valid name"),
        url: ConnectionUrl::parse("https://calendarmcp.googleapis.com/mcp/v1").expect("valid url"),
        publisher: None,
    }
}

pub(crate) fn item(at_ms: u64, title: &str) -> UpcomingItem {
    UpcomingItem {
        at_ms: Timestamp::new(at_ms),
        title: title.to_owned(),
    }
}

pub(crate) fn whole_rule(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        effect,
    }
}

/// The real gate's verdicts, without its change signal.
struct SilentGate(PermissionGate);

#[async_trait]
impl PlanGate for SilentGate {
    async fn review(
        &self,
        _turn_id: &TurnId,
        _calls: Vec<ToolCall>,
        _facts: &PlanFacts<'_>,
        _cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        Vec::new()
    }

    async fn unasked(&self, call: ToolCall) -> Option<ToolCall> {
        self.0.unasked(call).await
    }
}

pub(crate) struct Setup {
    pub(crate) bus: EventBus,
    pub(crate) events: broadcast::Receiver<EventEnvelope>,
    pub(crate) gate: PermissionGate,
    pub(crate) registry: Arc<ToolRegistry>,
    pub(crate) plugins: PluginHost,
    pub(crate) connections: ConnectionHost,
    pub(crate) watch: UpcomingWatch,
    pub(crate) calendar: Arc<CalendarControl>,
    pub(crate) clock: Arc<ManualClock>,
    pub(crate) hidden: Arc<AtomicBool>,
    launcher: Arc<RemindersLauncher>,
    /// `upcoming.changed` events seen while waiting for another lifecycle event
    /// (for example `ConnectionState::Connected`), so they are never lost.
    upcoming_queue: VecDeque<Option<UpcomingItem>>,
}

impl Setup {
    pub(crate) fn new(rules: Vec<PermissionRule>, with_calendar: bool, hidden: bool) -> Self {
        let bus = EventBus::new();
        let events = bus.subscribe();
        let gate = PermissionGate::new(
            bus.clone(),
            Arc::new(FakePaths),
            Arc::new(MemoryPermissionStore),
            OwnFolders {
                data: "/data/jarvis",
                models: "/data/jarvis/models",
                installation: &[],
            },
            PermissionSettings {
                revision: 0,
                rules,
                protected_folders: Vec::new(),
                forbidden_folders: Vec::new(),
                folder_deletion: false,
            },
            Arc::new(jarvis_protocol::mock::known_services()),
        )
        .expect("valid permission gate");
        let launcher = Arc::new(RemindersLauncher::default());
        let registry = Arc::new(ToolRegistry::new(
            Arc::clone(&launcher) as Arc<dyn McpLauncher>
        ));
        let loop_engine = Arc::new(AgentLoop::new(
            Arc::new(MockChatModel::new(Vec::new())),
            Arc::clone(&registry) as _,
            Arc::new(gate.clone()),
        ));
        let engine: Arc<dyn Engine> = Arc::clone(&loop_engine) as Arc<dyn Engine>;
        let servers: Arc<dyn ServerHost> = loop_engine;
        let plugins = PluginHost::new(
            engine,
            Arc::clone(&registry),
            bus.clone(),
            Arc::new(MemoryPluginStore),
            Arc::new(|| false),
            vec![reminders_plugin()],
        );
        let calendar = Arc::new(CalendarControl::default());
        let recorded = if with_calendar {
            vec![calendar_connection()]
        } else {
            Vec::new()
        };
        let connections = ConnectionHost::new(
            Arc::new(CalendarConnector {
                control: Arc::clone(&calendar),
            }),
            servers,
            Arc::new(MemoryConnectionStore),
            bus.clone(),
            recorded,
            Arc::new(known_services()),
        );
        let clock = Arc::new(ManualClock::new(NOW_MS));
        let hidden_flag = Arc::new(AtomicBool::new(hidden));
        let watch = UpcomingWatch::new(
            plugins.upcoming(),
            Arc::clone(&registry) as Arc<dyn UpcomingReader>,
            Arc::new(gate.clone()),
            bus.clone(),
            Arc::clone(&clock) as Arc<dyn Clock>,
            {
                let hidden = Arc::clone(&hidden_flag);
                Arc::new(move || hidden.load(Ordering::SeqCst))
            },
        );
        Self {
            bus,
            events,
            gate,
            registry,
            plugins,
            connections,
            watch,
            calendar,
            clock,
            hidden: hidden_flag,
            launcher,
            upcoming_queue: VecDeque::new(),
        }
    }

    /// Replaces the watcher with one whose gate never signals a change, so
    /// only its check before publishing can see a withdrawn right. Call
    /// before [`start_all`](Self::start_all).
    pub(crate) fn silence_gate_changes(&mut self) {
        let hidden = Arc::clone(&self.hidden);
        self.watch = UpcomingWatch::new(
            self.plugins.upcoming(),
            Arc::clone(&self.registry) as Arc<dyn UpcomingReader>,
            Arc::new(SilentGate(self.gate.clone())),
            self.bus.clone(),
            Arc::clone(&self.clock) as Arc<dyn Clock>,
            Arc::new(move || hidden.load(Ordering::SeqCst)),
        );
    }

    /// Publishes a successful call of another calendar tool, as a write does.
    pub(crate) fn publish_calendar_write(&self, id: &str) {
        let call_id = ToolCallId::new(id);
        self.bus.publish(
            None,
            Event::ToolCall {
                call: ToolCall {
                    id: call_id.clone(),
                    plugin_id: calendar_connection().id().owner(),
                    tool: "create_event".to_owned(),
                    arguments: json!({}),
                    decision: None,
                    summary: None,
                    label: None,
                },
            },
        );
        self.bus.publish(
            None,
            Event::ToolResult {
                result: ToolResult {
                    call_id,
                    content: Vec::new(),
                    outcome: ToolOutcome::Done,
                    undo: None,
                    receipt: None,
                    awaits: None,
                    answer: None,
                    names: None,
                },
                duration_ms: None,
            },
        );
    }

    pub(crate) async fn start_all(&mut self) {
        // Start and wait for the reminders plugin before starting connections,
        // so `ConnectionState::Connected` cannot arrive ahead of
        // `PluginState::Running` and be discarded here.
        self.plugins.start();
        self.next_event(|event| {
            matches!(
                event,
                Event::PluginState {
                    state: jarvis_protocol::PluginState::Running,
                    ..
                }
            )
            .then_some(())
        })
        .await;
        self.watch.start();
        self.connections.start();
    }

    pub(crate) async fn wait_connected(&mut self) {
        self.next_event(|event| {
            matches!(
                event,
                Event::ConnectionState {
                    state: ConnectionState::Connected { .. },
                    ..
                }
            )
            .then_some(())
        })
        .await;
    }

    pub(crate) async fn push_reminder(&self, next: Option<UpcomingItem>) {
        let sender = tokio::time::timeout(WAIT, async {
            loop {
                if let Some(sender) = self.launcher.notices.lock().clone() {
                    return sender;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("reminders notice sender ready");
        sender
            .send((
                PluginId::new("jarvis.reminders"),
                PluginNoticeMessage::Upcoming(PluginUpcoming { next }),
            ))
            .await
            .expect("reminders notice channel open");
    }

    pub(crate) async fn update_rules(&self, rules: Vec<PermissionRule>) {
        let CommandOutcome::PermissionSettings { mut settings, .. } = self
            .gate
            .try_handle(Command::PermissionSettings)
            .await
            .expect("gate handles permission.settings")
        else {
            panic!("expected permission settings");
        };
        settings.rules = rules;
        let outcome = self
            .gate
            .try_handle(Command::PermissionUpdate { settings })
            .await
            .expect("gate handles permission.update");
        assert_eq!(outcome, CommandOutcome::Accepted);
    }

    pub(crate) async fn wait_upcoming(&mut self) -> Option<UpcomingItem> {
        if let Some(next) = self.upcoming_queue.pop_front() {
            return next;
        }
        self.wait_event(|event| match event {
            Event::UpcomingChanged { next } => Some(next.clone()),
            _ => None,
        })
        .await
    }

    /// Awaits the next `upcoming.changed` without a tokio timer, safe on
    /// `start_paused = true` when the gate runs `spawn_blocking`.
    pub(crate) async fn next_upcoming_paused(&mut self) -> Option<UpcomingItem> {
        if let Some(next) = self.upcoming_queue.pop_front() {
            return next;
        }
        self.next_event(|event| match event {
            Event::UpcomingChanged { next } => Some(next.clone()),
            _ => None,
        })
        .await
    }

    async fn next_event<T>(&mut self, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
        loop {
            let envelope = self.events.recv().await.expect("bus open");
            if matches!(
                envelope.event,
                Event::PermissionRequest { .. } | Event::ToolPlan { .. }
            ) {
                panic!("background calendar check opened a card or plan");
            }
            if let Some(found) = pick(&envelope.event) {
                return found;
            }
            if let Event::UpcomingChanged { next } = envelope.event {
                self.upcoming_queue.push_back(next);
            }
        }
    }

    pub(crate) async fn wait_event<T>(&mut self, pick: impl FnMut(&Event) -> Option<T>) -> T {
        tokio::time::timeout(WAIT, self.next_event(pick))
            .await
            .expect("expected event in time")
    }

    /// Drains currently queued events and asserts none is a permission card or
    /// tool plan, returning all `upcoming.changed` values seen.
    pub(crate) fn drain_without_cards(&mut self) -> Vec<Option<UpcomingItem>> {
        let mut upcoming: Vec<Option<UpcomingItem>> = self.upcoming_queue.drain(..).collect();
        while let Ok(envelope) = self.events.try_recv() {
            match envelope.event {
                Event::PermissionRequest { .. } | Event::ToolPlan { .. } => {
                    panic!("background calendar check opened a card or plan");
                }
                Event::UpcomingChanged { next } => upcoming.push(next),
                _ => {}
            }
        }
        upcoming
    }

    pub(crate) async fn shutdown(self) {
        self.watch.shutdown().await;
        self.connections.shutdown().await;
        self.plugins.shutdown().await;
    }
}

pub(crate) async fn settle() {
    tokio::time::sleep(Duration::from_millis(20)).await;
    for _ in 0..40 {
        tokio::task::yield_now().await;
    }
}
