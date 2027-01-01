//! Harness for the calendar home-line integration tests: wires the real
//! [`PermissionGate`], [`ToolRegistry`], [`AgentLoop`], [`ConnectionHost`],
//! [`PluginHost`], [`jarvis_core::HomeBoard`] and [`HomeWatch`] over an
//! in-memory fake calendar MCP server and an injected clock.

#![expect(
    clippy::expect_used,
    reason = "test harness helpers assert setup invariants"
)]

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{
    AgentLoop, Clock, ConnectionHost, EventBus, HomeReader, HomeWatch, OwnFolders, PermissionGate,
    PlanFacts, PlanGate, PluginHost, Reviewed, ToolRegistry,
};
use jarvis_protocol::mock::{MockChatModel, known_services};
use jarvis_protocol::{
    Command, CommandOutcome, Connection, ConnectionId, ConnectionState, ConnectionText,
    ConnectionUrl, Decision, Engine, Event, EventEnvelope, HomeEntry, HomeLine, Localized,
    McpLauncher, PermissionRule, PermissionSettings, PluginHomeLine, PluginId, PluginNoticeMessage,
    ServerHost, Timestamp, ToolCall, ToolCallId, ToolOutcome, ToolResult, TurnId,
};
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

#[path = "harness/fakes.rs"]
mod fakes;

use fakes::{
    CalendarConnector, FakePaths, MemoryConnectionStore, MemoryPermissionStore, MemoryPluginStore,
    RemindersLauncher, reminders_plugin,
};
pub(crate) use fakes::{CalendarControl, CalendarSession, ManualClock};

/// Initial wall clock in milliseconds (`2026-12-25T10:00:00Z`).
pub(crate) const NOW_MS: u64 = 1_798_192_800_000;

/// One hour in milliseconds.
pub(crate) const HOUR_MS: u64 = 60 * 60 * 1_000;

/// Timeout for test event waits.
pub(crate) const WAIT: Duration = Duration::from_secs(5);

pub(crate) fn calendar_connection() -> Connection {
    Connection::Online {
        id: ConnectionId::new("agenda-1"),
        name: ConnectionText::new("Google Agenda").expect("valid name"),
        url: ConnectionUrl::parse("https://calendarmcp.googleapis.com/mcp/v1").expect("valid url"),
        publisher: None,
    }
}

/// The line a connected source's nearest event becomes at [`NOW_MS`].
pub(crate) fn item(at_ms: u64, title: &str) -> HomeLine {
    let at = Timestamp::new(at_ms);
    let now = Timestamp::new(NOW_MS);
    let lead = |time: Timestamp| {
        let ms = i64::try_from(time.get()).ok()?;
        let local = jiff::Timestamp::from_millisecond(ms)
            .ok()?
            .to_zoned_datetime(jiff::tz::TimeZone::system());
        Some(local)
    };
    let lead = match (lead(at), lead(now)) {
        (Some(at), Some(now)) => {
            let format = if at.date() == now.date() {
                "%H:%M"
            } else {
                "%d/%m %H:%M"
            };
            Some(Localized::new(at.strftime(format).to_string()))
        }
        _ => None,
    };
    HomeLine {
        lead,
        text: Localized::new(title),
        until_ms: Some(at),
        open: None,
    }
}

pub(crate) fn whole_rule(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        effect,
    }
}

/// The sources hidden by the legacy setting these tests start from.
fn hidden_sources() -> Vec<PluginId> {
    vec![
        PluginId::new("jarvis.reminders"),
        calendar_connection().id().owner(),
    ]
}

/// The line fields of a `HomeEntry`.
pub(crate) fn line_of(entry: &HomeEntry) -> HomeLine {
    HomeLine {
        lead: entry.lead.clone(),
        text: entry.text.clone(),
        until_ms: entry.until_ms,
        open: entry.open,
    }
}

/// A published line of `source` with `line`'s fields.
pub(crate) fn entry(source: &str, line: HomeLine) -> HomeEntry {
    HomeEntry {
        source: PluginId::new(source),
        lead: line.lead,
        text: line.text,
        until_ms: line.until_ms,
        open: line.open,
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
    pub(crate) watch: HomeWatch,
    pub(crate) calendar: Arc<CalendarControl>,
    pub(crate) clock: Arc<ManualClock>,
    pub(crate) hidden: Arc<Mutex<Vec<PluginId>>>,
    launcher: Arc<RemindersLauncher>,
    /// `home.changed` events seen while waiting for another lifecycle event
    /// (for example `ConnectionState::Connected`), so they are never lost.
    upcoming_queue: VecDeque<Vec<HomeEntry>>,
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
        let hidden_flag = Arc::new(Mutex::new(if hidden {
            hidden_sources()
        } else {
            Vec::new()
        }));
        let watch = HomeWatch::new(
            plugins.home(),
            Arc::clone(&registry) as Arc<dyn HomeReader>,
            Arc::new(gate.clone()),
            bus.clone(),
            Arc::clone(&clock) as Arc<dyn Clock>,
            {
                let hidden = Arc::clone(&hidden_flag);
                Arc::new(move || hidden.lock().clone())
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
        self.watch = HomeWatch::new(
            self.plugins.home(),
            Arc::clone(&self.registry) as Arc<dyn HomeReader>,
            Arc::new(SilentGate(self.gate.clone())),
            self.bus.clone(),
            Arc::clone(&self.clock) as Arc<dyn Clock>,
            Arc::new(move || hidden.lock().clone()),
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
                    recorded: None,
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

    pub(crate) fn hidden_list(&self) -> Vec<PluginId> {
        self.hidden.lock().clone()
    }

    pub(crate) fn set_hidden(&self, hidden: bool) {
        let mut sources = self.hidden.lock();
        if hidden {
            *sources = hidden_sources();
        } else {
            sources.clear();
        }
    }

    pub(crate) async fn push_reminder(&self, line: Option<HomeLine>) {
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
                PluginNoticeMessage::Home(PluginHomeLine { line }),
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

    pub(crate) async fn wait_lines(&mut self) -> Vec<HomeEntry> {
        if let Some(lines) = self.upcoming_queue.pop_front() {
            return lines;
        }
        self.wait_event(|event| match event {
            Event::HomeChanged { lines } => Some(lines.clone()),
            _ => None,
        })
        .await
    }

    pub(crate) async fn wait_upcoming(&mut self) -> Option<HomeLine> {
        let lines = self.wait_lines().await;
        lines.into_iter().find_map(|entry| {
            (entry.source == calendar_connection().id().owner()).then(|| line_of(&entry))
        })
    }

    /// Awaits the next `home.changed` without a tokio timer, safe on
    /// `start_paused = true` when the gate runs `spawn_blocking`.
    pub(crate) async fn next_upcoming_paused(&mut self) -> Option<HomeLine> {
        if let Some(lines) = self.upcoming_queue.pop_front() {
            return lines.first().map(line_of);
        }
        let lines = self
            .next_event(|event| match event {
                Event::HomeChanged { lines } => Some(lines.clone()),
                _ => None,
            })
            .await;
        lines.first().map(line_of)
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
            if let Event::HomeChanged { lines } = envelope.event {
                self.upcoming_queue.push_back(lines);
            }
        }
    }

    pub(crate) async fn wait_event<T>(&mut self, pick: impl FnMut(&Event) -> Option<T>) -> T {
        tokio::time::timeout(WAIT, self.next_event(pick))
            .await
            .expect("expected event in time")
    }

    /// Drains currently queued events and asserts none is a permission card or
    /// tool plan, returning all `home.changed` values seen.
    pub(crate) fn drain_without_cards(&mut self) -> Vec<Vec<HomeEntry>> {
        let mut home: Vec<Vec<HomeEntry>> = self.upcoming_queue.drain(..).collect();
        while let Ok(envelope) = self.events.try_recv() {
            match envelope.event {
                Event::PermissionRequest { .. } | Event::ToolPlan { .. } => {
                    panic!("background calendar check opened a card or plan");
                }
                Event::HomeChanged { lines } => home.push(lines),
                _ => {}
            }
        }
        home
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
