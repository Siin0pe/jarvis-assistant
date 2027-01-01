//! In-memory fakes behind the calendar home-line tests: the clock, the
//! stores, the calendar MCP session and connector, and the reminders plugin.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_core::{BuiltinPlugin, Clock, PathLookup, PathResolver};
use jarvis_protocol::{
    CallCard, CallRefusal, ConnectError, Connection, ConnectionId, ConnectionMetadata,
    ConnectionStore, ConnectionUrl, HomeLine, HomeLineRequest, HomeLineSource, HomeSurface, Lang,
    Localized, McpConnector, McpLauncher, McpServerSpec, McpSession, NoticeSender, PLUGIN_API,
    PermissionSettings, PermissionStore, PluginEngineSpec, PluginId, PluginManifest, PluginMeta,
    PluginPermission, PluginStore, ProcessExit, RecordedSettings, SecretValues, SettingDecl,
    SettingValue, StoreError, Timestamp, ToolCall, ToolOutcome, ToolResult, ToolSpec, TurnId,
};
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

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
pub(super) struct FakePaths;

impl PathResolver for FakePaths {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> io::Result<String> {
        Ok(path.to_owned())
    }

    fn holds_entries(&self, _path: &str) -> std::io::Result<bool> {
        Ok(false)
    }
}

#[derive(Debug, Default)]
pub(super) struct MemoryPermissionStore;

impl PermissionStore for MemoryPermissionStore {
    fn save(&self, _settings: &PermissionSettings) -> Result<(), StoreError> {
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct MemoryPluginStore;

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
pub(super) struct MemoryConnectionStore;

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
    /// Line returned by the source.
    pub(crate) next: Mutex<Option<HomeLine>>,
    /// Number of line reads reached.
    pub(crate) reads: AtomicUsize,
    /// Makes the next line read panic.
    pub(crate) panic_next: AtomicBool,
    /// Optional gate to hold a line read open mid-flight.
    pub(crate) hold: Mutex<Option<(Arc<Notify>, Arc<Notify>)>>,
}

impl CalendarControl {
    pub(crate) fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    pub(crate) fn set_next(&self, line: Option<HomeLine>) {
        *self.next.lock() = line;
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

    fn home_line_source(&self) -> Option<&dyn HomeLineSource> {
        Some(self as &dyn HomeLineSource)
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
            recorded: None,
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

#[async_trait]
impl HomeLineSource for CalendarSession {
    fn request(&self) -> Option<HomeLineRequest> {
        Some(HomeLineRequest {
            tool: "list_events".to_owned(),
            arguments: json!({ "orderBy": "startTime" }),
        })
    }

    async fn line(
        &self,
        call: &ToolCall,
        now: Timestamp,
        cancel: CancellationToken,
    ) -> Option<HomeLine> {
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
        let line = self.control.next.lock().clone();
        line.filter(|line| line.until_ms.is_some_and(|at| at > now))
    }
}

pub(super) struct CalendarConnector {
    pub(super) control: Arc<CalendarControl>,
}

#[async_trait]
impl McpConnector for CalendarConnector {
    fn can_sign_in(&self, _url: &ConnectionUrl) -> bool {
        true
    }

    fn home_line(&self, _connection: &Connection) -> bool {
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
/// be pushed into the shared [`HomeBoard`](jarvis_core::HomeBoard).
#[derive(Default)]
pub(super) struct RemindersLauncher {
    pub(super) notices: Mutex<Option<NoticeSender>>,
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
            recorded: None,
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

pub(super) fn reminders_plugin() -> BuiltinPlugin {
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
            front: Some(jarvis_protocol::FrontSurface {
                window: Some(jarvis_protocol::PluginWindow {
                    page: "window/index.html".to_owned(),
                }),
            }),
            home: Some(HomeSurface {
                line: true,
                read: None,
                credit: None,
            }),
            settings: Vec::new(),
            accounts: Vec::new(),
        },
        engine: Some(PluginEngineSpec {
            plugin_id: id,
            servers: vec![McpServerSpec {
                name: "reminders".to_owned(),
                prepare_cards: false,
                home_read: None,
                command: "reminders".to_owned(),
                args: Vec::new(),
                env: Vec::new(),
                accounts: None,
            }],
            skills: Vec::new(),
            tools: Vec::new(),
        }),
        enabled: true,
        icon_svg: None,
        team: true,
    }
}
