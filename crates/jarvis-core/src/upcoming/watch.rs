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
use tokio::sync::{broadcast, watch};
use tokio::task::{Id, JoinError, JoinHandle, JoinSet};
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
        let runner = Runner {
            upcoming: self.upcoming.clone(),
            reader: Arc::clone(&self.reader),
            gate: Arc::clone(&self.gate),
            clock: Arc::clone(&self.clock),
            hidden_flag: Arc::clone(&self.hidden),
            hidden: (self.hidden)(),
            events,
            gate_changes,
            reads: JoinSet::new(),
            cancel: cancel.clone(),
            sources: BTreeMap::new(),
            pending_calls: VecDeque::new(),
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
    /// The read currently in flight, if any.
    in_flight: Option<Read>,
}

struct Read {
    /// The task's id: a result of any other task is stale and dropped.
    task: Id,
    /// When the read was asked: it only reports what starts after that.
    asked_at: Timestamp,
    cancel: CancellationToken,
}

impl SourceState {
    fn cancel_in_flight(&mut self) {
        if let Some(read) = self.in_flight.take() {
            read.cancel.cancel();
        }
    }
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
    /// The reads under way: at most one live per source, a cancelled one
    /// ends at once.
    reads: JoinSet<Option<UpcomingItem>>,
    cancel: CancellationToken,
    sources: BTreeMap<PluginId, SourceState>,
    pending_calls: VecDeque<(ToolCallId, PluginId)>,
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
                Some(done) = self.reads.join_next_with_id() => {
                    self.handle_read_end(done).await;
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
        while self.reads.join_next().await.is_some() {}
    }

    /// Whether the line is hidden: the setting itself is asked too, as its
    /// `settings.changed` may still wait behind what is handled now.
    fn is_hidden(&self) -> bool {
        self.hidden || (self.hidden_flag)()
    }

    /// A read task ended. One that panicked counts as having found nothing,
    /// so its source keeps refreshing.
    async fn handle_read_end(&mut self, end: Result<(Id, Option<UpcomingItem>), JoinError>) {
        match end {
            Ok((task, item)) => self.handle_read_done(task, item).await,
            Err(err) => {
                if err.is_panic() {
                    tracing::error!("upcoming source read panicked");
                }
                self.handle_read_done(err.id(), None).await;
            }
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
    async fn handle_read_done(&mut self, task: Id, item: Option<UpcomingItem>) {
        let Some((owner, asked_at)) = self.sources.iter_mut().find_map(|(owner, source)| {
            let read = source.in_flight.take_if(|read| read.task == task)?;
            Some((owner.clone(), read.asked_at))
        }) else {
            return;
        };
        let Some(request) = self.reader.upcoming_request(&owner) else {
            self.close_source(&owner);
            return;
        };
        if self
            .gate
            .unasked(build_call(&owner, request))
            .await
            .is_none()
        {
            if let Some(source) = self.sources.get_mut(&owner) {
                source.permitted = false;
                source.shown_at = None;
                source.next_refresh = None;
            }
            self.upcoming.set(&owner, None);
            return;
        }
        // Asked after the gate's answer: the line may be hidden meanwhile.
        if self.is_hidden() {
            if let Some(source) = self.sources.get_mut(&owner) {
                source.shown_at = None;
                source.next_refresh = None;
            }
            self.upcoming.set(&owner, None);
            return;
        }
        let now = self.clock.now();
        // What started while it was being read hides what follows it: read
        // again at once. A reader only reports what starts after `asked_at`,
        // so each such read asks later than the last.
        let started_meanwhile = item
            .as_ref()
            .is_some_and(|item| item.at_ms > asked_at && item.at_ms <= now);
        let item = item.filter(|item| item.at_ms > now);
        if let Some(source) = self.sources.get_mut(&owner) {
            source.shown_at = item.as_ref().map(|item| item.at_ms);
            source.next_refresh = Some(Instant::now() + REFRESH_EVERY);
        }
        self.upcoming.set(&owner, item);
        if started_meanwhile {
            self.reread_owner(&owner).await;
        }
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
        if self.is_hidden() {
            return;
        }
        let Some(source) = self.sources.get_mut(owner) else {
            return;
        };
        source.cancel_in_flight();
        let cancel = self.cancel.child_token();
        let read_cancel = cancel.clone();
        let reader = Arc::clone(&self.reader);
        let asked_at = self.clock.now();
        let owner = owner.clone();
        let task = self.reads.spawn(async move {
            let _cancel_on_drop = read_cancel.clone().drop_guard();
            let read = reader.next_event(&call, asked_at, read_cancel.clone());
            match tokio::time::timeout(TOOL_TIMEOUT, read).await {
                Ok(item) => item,
                Err(_elapsed) => {
                    read_cancel.cancel();
                    tracing::warn!(
                        plugin_id = %owner,
                        limit_s = TOOL_TIMEOUT.as_secs(),
                        "upcoming source read timed out"
                    );
                    None
                }
            }
        });
        source.in_flight = Some(Read {
            task: task.id(),
            asked_at,
            cancel,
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
            if !source.permitted {
                continue;
            }
            // A start clears its item even during a read; a refresh waits.
            if source.in_flight.is_none()
                && let Some(refresh) = source.next_refresh
            {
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
            if !source.permitted {
                continue;
            }
            let started = source.shown_at.is_some_and(|at| at <= wall_now);
            let refresh_due = source.next_refresh.is_some_and(|at| at <= mono_now);
            if started {
                source.shown_at = None;
                self.upcoming.set(owner, None);
            }
            if source.in_flight.is_none() && (started || refresh_due) {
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
