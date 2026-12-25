//! Background watcher for connected sources that can report a nearest
//! upcoming item without the model (for example Google Agenda, ADR-0151).
//!
//! A source is read only when `hideUpcoming` is false and [`PlanGate::unasked`]
//! accepts its request (a whole-tool « Toujours » rule, with no card opened).
//! Permission, connection and visibility are checked again before publishing,
//! so a right withdrawn or a disconnect mid-read publishes nothing.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    ConnectionState, Event, NextEventRequest, PluginId, Timestamp, ToolCall, ToolCallId,
    ToolOutcome, UpcomingItem,
};
use parking_lot::Mutex;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::board::Upcoming;
use super::ports::UpcomingReader;
use crate::agent::{PlanGate, TOOL_TIMEOUT};
use crate::clock::Clock;
use crate::events::EventBus;

/// How often a permitted connected source is read again when nothing else
/// triggers a refresh: 5 minutes (ADR-0086 precedent, ADR-0151, proposed).
pub const REFRESH_EVERY: Duration = Duration::from_mins(5);

/// In-flight read results waiting for the watcher task; at most one read per
/// connected source runs at once, so 16 holds more than any desktop setup.
const READ_RESULTS_KEPT: usize = 16;

/// Running tool calls tracked on connected upcoming sources so a write
/// triggers an immediate refresh when its `tool.result` arrives. Past this,
/// the oldest entry is dropped.
const PENDING_CALLS_KEPT: usize = 64;

/// Whether the user hid the upcoming line
/// ([`DisplaySettings::hide_upcoming`](jarvis_protocol::DisplaySettings::hide_upcoming)),
/// read at start and after any bus lag so the watcher never keeps a stale flag.
pub type HiddenFlag = Arc<dyn Fn() -> bool + Send + Sync>;

/// Owns the single background task that reads permitted connected sources and
/// publishes their nearest item into [`Upcoming`].
pub struct UpcomingWatch {
    upcoming: Upcoming,
    reader: Arc<dyn UpcomingReader>,
    gate: Arc<dyn PlanGate>,
    bus: EventBus,
    clock: Arc<dyn Clock>,
    hidden: HiddenFlag,
    /// Cancels the task on drop (concurrency rule: `DropGuard`, no hand-written `Drop`).
    run: Mutex<Option<(DropGuard, JoinHandle<()>)>>,
}

impl std::fmt::Debug for UpcomingWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpcomingWatch").finish_non_exhaustive()
    }
}

impl UpcomingWatch {
    /// Builds a watcher sharing `upcoming` with the plugin host. Nothing runs
    /// until [`start`](Self::start).
    #[must_use]
    pub fn new(
        upcoming: Upcoming,
        reader: Arc<dyn UpcomingReader>,
        gate: Arc<dyn PlanGate>,
        bus: EventBus,
        clock: Arc<dyn Clock>,
        hidden: HiddenFlag,
    ) -> Self {
        Self {
            upcoming,
            reader,
            gate,
            bus,
            clock,
            hidden,
            run: Mutex::new(None),
        }
    }

    /// Starts the watcher task if it is not already running. Subscribes to
    /// the bus and the gate before spawning so no event published right after
    /// `start` returns is missed.
    pub fn start(&self) {
        let mut slot = self.run.lock();
        if slot.is_some() {
            return;
        }
        let events = self.bus.subscribe();
        let gate_changes = self.gate.changes();
        let cancel = CancellationToken::new();
        let (results_tx, results_rx) = mpsc::channel(READ_RESULTS_KEPT);
        let runner = Runner {
            upcoming: self.upcoming.clone(),
            reader: Arc::clone(&self.reader),
            gate: Arc::clone(&self.gate),
            clock: Arc::clone(&self.clock),
            hidden_flag: Arc::clone(&self.hidden),
            hidden: (self.hidden)(),
            events,
            gate_changes,
            results_tx,
            results_rx,
            cancel: cancel.clone(),
            sources: BTreeMap::new(),
            pending_calls: VecDeque::new(),
            next_gen: 0,
        };
        let handle = tokio::spawn(runner.run());
        *slot = Some((cancel.drop_guard(), handle));
    }

    /// Cancels the watcher and every in-flight read and waits for it to end.
    pub async fn shutdown(&self) {
        let running = self.run.lock().take();
        if let Some((guard, handle)) = running {
            guard.disarm().cancel();
            if let Err(err) = handle.await
                && err.is_panic()
            {
                tracing::error!("upcoming watch task panicked");
            }
        }
    }
}

#[derive(Default)]
struct SourceState {
    /// Whether the gate allowed this source on the last check.
    permitted: bool,
    /// Start time of the item currently held for this source, to refresh as
    /// soon as it begins.
    shown_at: Option<Timestamp>,
    /// Next periodic refresh instant.
    next_refresh: Option<Instant>,
    /// Generation id and cancel token of the read currently in flight, if any.
    in_flight: Option<(u64, CancellationToken)>,
}

impl SourceState {
    fn cancel_in_flight(&mut self) {
        if let Some((_, token)) = self.in_flight.take() {
            token.cancel();
        }
    }
}

struct ReadDone {
    owner: PluginId,
    generation: u64,
    item: Option<UpcomingItem>,
}

struct Runner {
    upcoming: Upcoming,
    reader: Arc<dyn UpcomingReader>,
    gate: Arc<dyn PlanGate>,
    clock: Arc<dyn Clock>,
    hidden_flag: HiddenFlag,
    hidden: bool,
    events: broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    gate_changes: Option<watch::Receiver<u64>>,
    results_tx: mpsc::Sender<ReadDone>,
    results_rx: mpsc::Receiver<ReadDone>,
    cancel: CancellationToken,
    sources: BTreeMap<PluginId, SourceState>,
    pending_calls: VecDeque<(ToolCallId, PluginId)>,
    next_gen: u64,
}

impl Runner {
    async fn run(mut self) {
        self.sync_sources(false).await;
        loop {
            let deadline = self.next_deadline();
            tokio::select! {
                biased;
                () = self.cancel.cancelled() => break,
                changed = gate_changed(&mut self.gate_changes) => {
                    if changed {
                        self.sync_sources(false).await;
                    } else {
                        self.gate_changes = None;
                    }
                }
                done = self.results_rx.recv() => {
                    match done {
                        Some(done) => self.handle_read_done(done).await,
                        None => break,
                    }
                }
                received = self.events.recv() => {
                    match received {
                        Ok(envelope) => self.handle_event(envelope.event).await,
                        Err(broadcast::error::RecvError::Lagged(missed)) => {
                            tracing::debug!(missed, "upcoming watch lagged on event bus; refreshing");
                            self.handle_lagged().await;
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                () = sleep_until(deadline) => {
                    self.fire_due().await;
                }
            }
        }
        for source in self.sources.values_mut() {
            source.cancel_in_flight();
        }
    }

    async fn handle_event(&mut self, event: Event) {
        match event {
            Event::ConnectionState {
                connection_id,
                state,
            } => {
                let owner = connection_id.owner();
                match state {
                    ConnectionState::Connected { .. } => self.sync_sources(false).await,
                    ConnectionState::Disconnected | ConnectionState::Failed { .. } => {
                        self.close_source(&owner);
                    }
                    ConnectionState::Authorizing | ConnectionState::Connecting => {}
                }
            }
            Event::ConnectionRemoved { connection_id } => {
                self.close_source(&connection_id.owner());
            }
            Event::SettingsChanged { settings } => {
                let now_hidden = settings.display.hide_upcoming;
                if now_hidden == self.hidden {
                    return;
                }
                self.hidden = now_hidden;
                if now_hidden {
                    self.clear_all_items();
                } else {
                    self.sync_sources(true).await;
                }
            }
            Event::ToolCall { call } => {
                if self.sources.contains_key(&call.plugin_id)
                    && self
                        .reader
                        .upcoming_request(&call.plugin_id)
                        .is_some_and(|req| req.tool != call.tool)
                {
                    if self.pending_calls.len() == PENDING_CALLS_KEPT {
                        self.pending_calls.pop_front();
                    }
                    self.pending_calls.push_back((call.id, call.plugin_id));
                }
            }
            Event::ToolResult { result, .. } => {
                if let Some(pos) = self
                    .pending_calls
                    .iter()
                    .position(|(id, _)| id == &result.call_id)
                    && let Some((_, owner)) = self.pending_calls.remove(pos)
                    && result.outcome == ToolOutcome::Done
                    && !self.hidden
                {
                    self.reread_owner(&owner).await;
                }
            }
            _ => {}
        }
    }

    async fn handle_lagged(&mut self) {
        self.pending_calls.clear();
        self.hidden = (self.hidden_flag)();
        if self.hidden {
            self.sync_sources(false).await;
            self.clear_all_items();
        } else {
            self.sync_sources(true).await;
        }
    }

    /// Re-verifies connection, visibility and permission before publishing a
    /// completed read so a disconnect, hide or withdrawn right mid-read never
    /// publishes an event.
    async fn handle_read_done(&mut self, done: ReadDone) {
        let Some(source) = self.sources.get_mut(&done.owner) else {
            return;
        };
        if source
            .in_flight
            .as_ref()
            .is_none_or(|(gen_id, _)| *gen_id != done.generation)
        {
            return;
        }
        source.in_flight = None;
        if self.hidden {
            source.shown_at = None;
            source.next_refresh = None;
            self.upcoming.set(&done.owner, None);
            return;
        }
        let Some(request) = self.reader.upcoming_request(&done.owner) else {
            self.close_source(&done.owner);
            return;
        };
        if self
            .gate
            .unasked(build_call(&done.owner, request))
            .await
            .is_none()
        {
            if let Some(source) = self.sources.get_mut(&done.owner) {
                source.permitted = false;
                source.shown_at = None;
                source.next_refresh = None;
            }
            self.upcoming.set(&done.owner, None);
            return;
        }
        let now = self.clock.now();
        let item = done.item.filter(|item| item.at_ms > now);
        if let Some(source) = self.sources.get_mut(&done.owner) {
            source.shown_at = item.as_ref().map(|item| item.at_ms);
            source.next_refresh = Some(Instant::now() + REFRESH_EVERY);
        }
        self.upcoming.set(&done.owner, item);
    }

    /// Reconciles tracked sources with what the registry currently holds and
    /// what the gate currently allows.
    async fn sync_sources(&mut self, force_reread: bool) {
        let attached: BTreeMap<PluginId, NextEventRequest> =
            self.reader.upcoming_requests().into_iter().collect();
        let gone: Vec<PluginId> = self
            .sources
            .keys()
            .filter(|owner| !attached.contains_key(*owner))
            .cloned()
            .collect();
        for owner in gone {
            self.close_source(&owner);
        }
        for (owner, request) in attached {
            if let Entry::Vacant(slot) = self.sources.entry(owner.clone()) {
                slot.insert(SourceState::default());
                self.upcoming.open(&owner);
            }
            let approved = self.gate.unasked(build_call(&owner, request)).await;
            match approved {
                None => {
                    if let Some(source) = self.sources.get_mut(&owner) {
                        source.cancel_in_flight();
                        source.permitted = false;
                        source.shown_at = None;
                        source.next_refresh = None;
                    }
                    self.upcoming.set(&owner, None);
                }
                Some(call) => {
                    let should_read = self.sources.get_mut(&owner).is_some_and(|source| {
                        let was_permitted = source.permitted;
                        source.permitted = true;
                        !was_permitted || force_reread
                    });
                    if should_read && !self.hidden {
                        self.start_read(&owner, call);
                    }
                }
            }
        }
    }

    async fn reread_owner(&mut self, owner: &PluginId) {
        let Some(request) = self.reader.upcoming_request(owner) else {
            self.close_source(owner);
            return;
        };
        match self.gate.unasked(build_call(owner, request)).await {
            Some(call) if !self.hidden => {
                if let Some(source) = self.sources.get_mut(owner) {
                    source.permitted = true;
                }
                self.start_read(owner, call);
            }
            Some(_) => {}
            None => {
                if let Some(source) = self.sources.get_mut(owner) {
                    source.cancel_in_flight();
                    source.permitted = false;
                    source.shown_at = None;
                    source.next_refresh = None;
                }
                self.upcoming.set(owner, None);
            }
        }
    }

    fn close_source(&mut self, owner: &PluginId) {
        if let Some(mut source) = self.sources.remove(owner) {
            source.cancel_in_flight();
            self.upcoming.close(owner);
        }
        self.pending_calls.retain(|(_, id)| id != owner);
    }

    fn clear_all_items(&mut self) {
        for (owner, source) in &mut self.sources {
            source.cancel_in_flight();
            source.shown_at = None;
            source.next_refresh = None;
            self.upcoming.set(owner, None);
        }
    }

    fn start_read(&mut self, owner: &PluginId, call: ToolCall) {
        let Some(source) = self.sources.get_mut(owner) else {
            return;
        };
        source.cancel_in_flight();
        self.next_gen = self.next_gen.wrapping_add(1);
        let generation = self.next_gen;
        let read_cancel = self.cancel.child_token();
        source.in_flight = Some((generation, read_cancel.clone()));
        let reader = Arc::clone(&self.reader);
        let now = self.clock.now();
        let owner = owner.clone();
        let results_tx = self.results_tx.clone();
        tokio::spawn(async move {
            let _cancel_on_drop = read_cancel.clone().drop_guard();
            // A child token for the MCP call alone so a 30 s timeout cancels
            // the request without suppressing the `ReadDone` reply that clears
            // `in_flight` and schedules the next refresh.
            let call_cancel = read_cancel.child_token();
            let _call_on_drop = call_cancel.clone().drop_guard();
            let item = match tokio::time::timeout(
                TOOL_TIMEOUT,
                reader.next_event(&call, now, call_cancel.clone()),
            )
            .await
            {
                Ok(item) => item,
                Err(_elapsed) => {
                    call_cancel.cancel();
                    tracing::warn!(
                        plugin_id = %owner,
                        limit_s = TOOL_TIMEOUT.as_secs(),
                        "upcoming source read timed out"
                    );
                    None
                }
            };
            let done = ReadDone {
                owner,
                generation,
                item,
            };
            tokio::select! {
                biased;
                () = read_cancel.cancelled() => {}
                sent = results_tx.send(done) => {
                    if sent.is_err() {
                        tracing::debug!("upcoming watch stopped before read finished");
                    }
                }
            }
        });
    }

    fn next_deadline(&self) -> Option<Instant> {
        if self.hidden {
            return None;
        }
        let wall_now = self.clock.now().get();
        let mono_now = Instant::now();
        let mut earliest: Option<Instant> = None;
        for source in self.sources.values() {
            if !source.permitted || source.in_flight.is_some() {
                continue;
            }
            if let Some(refresh) = source.next_refresh {
                earliest = Some(earliest.map_or(refresh, |cur| cur.min(refresh)));
            }
            if let Some(shown_at) = source.shown_at {
                let wait_ms = shown_at.get().saturating_sub(wall_now);
                let start_at = mono_now + Duration::from_millis(wait_ms);
                earliest = Some(earliest.map_or(start_at, |cur| cur.min(start_at)));
            }
        }
        earliest
    }

    async fn fire_due(&mut self) {
        if self.hidden {
            return;
        }
        let wall_now = self.clock.now();
        let mono_now = Instant::now();
        let mut due = Vec::new();
        for (owner, source) in &mut self.sources {
            if !source.permitted || source.in_flight.is_some() {
                continue;
            }
            let started = source.shown_at.is_some_and(|at| at <= wall_now);
            let refresh_due = source.next_refresh.is_some_and(|at| at <= mono_now);
            if started || refresh_due {
                if started {
                    source.shown_at = None;
                    self.upcoming.set(owner, None);
                }
                source.next_refresh = None;
                due.push(owner.clone());
            }
        }
        for owner in due {
            self.reread_owner(&owner).await;
        }
    }
}

fn build_call(owner: &PluginId, request: NextEventRequest) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("upcoming"),
        plugin_id: owner.clone(),
        tool: request.tool.to_owned(),
        arguments: request.arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

async fn gate_changed(changes: &mut Option<watch::Receiver<u64>>) -> bool {
    match changes {
        Some(rx) => rx.changed().await.is_ok(),
        None => std::future::pending().await,
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}
