//! The MCP side: the tools, their arguments from the model, and the task
//! that rings the reminders with no call at all.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_protocol::{Localized, MCP_META_ANSWER, MCP_META_NAMES, MCP_META_TURN_ID};
use parking_lot::Mutex;
use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{NotificationContext, RequestContext, RoleServer};
use serde_json::{Map, Value};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::day_code::{self, Shift};
use crate::error::RemindersError;
use crate::model::{Repeat, system_zone};
use crate::names::RemindersTool;
use crate::period::Period;
use crate::ring::{self, Reminders, SNOOZE_MINUTES};
use crate::spoken;
use crate::store::{Change, NewReminder, Store};
use crate::wanted::{lines, names};

mod args;
mod first;
mod retime;
mod tools;

use args::{CreateArgs, IdArgs, ListArgs, SnoozeArgs, UpdateArgs};
use retime::NewDate;

/// Notices waiting for the client: enough for several reminders ringing
/// together. The scheduler waits when it is full, so none is dropped.
const NOTICES_KEPT: usize = 8;

/// What the model reads after a reminder whose delay the plugin counted. It
/// listed the reminders after a timer and said the date of another one
/// (JAR-526).
const COUNTED_FROM_NOW: &str = " It rings after that delay, counted from now. The user only needs \
     to hear that it is set, with the delay they gave: list nothing, and say no other date.";

/// What the model reads after a reminder moved by the time added to it or taken
/// off.
const COUNTED_FROM_ITS_END: &str = " The time was added to its old end, or taken off it. The user \
     only needs to hear the new time: list nothing, and work nothing out.";

/// The times added or taken off in the last turn that changed one, so that
/// each counts once. Kept in memory: a restart of the plugin forgets it.
#[derive(Debug, Default)]
struct Added {
    turn: String,
    changes: Vec<(String, Shift)>,
}

impl Added {
    fn holds(&self, turn: &str, id: &str, shift: Shift) -> bool {
        self.turn == turn
            && self
                .changes
                .iter()
                .any(|(done, by)| done == id && *by == shift)
    }

    fn record(&mut self, turn: &str, id: &str, shift: Shift) {
        if self.turn != turn {
            turn.clone_into(&mut self.turn);
            self.changes.clear();
        }
        self.changes.push((id.to_owned(), shift));
    }
}

/// Cancels the server's tasks when the last clone of it goes.
struct Stop(CancellationToken);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// The reminders plugin's MCP server.
#[derive(Clone)]
pub struct RemindersServer {
    reminders: Arc<Reminders>,
    stop: Arc<Stop>,
    started: Arc<AtomicBool>,
    /// Read and written under the reminders' lock.
    added: Arc<Mutex<Added>>,
}

impl std::fmt::Debug for RemindersServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemindersServer").finish_non_exhaustive()
    }
}

impl RemindersServer {
    /// The server over the reminders of `folder`.
    ///
    /// # Errors
    ///
    /// [`RemindersError`] when the file cannot be read or is not one this
    /// build can use.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, RemindersError> {
        Ok(Self {
            reminders: Arc::new(ring::open(folder.into())?),
            stop: Arc::new(Stop(CancellationToken::new())),
            started: Arc::new(AtomicBool::new(false)),
            added: Arc::default(),
        })
    }

    /// Creates a reminder.
    async fn create(
        &self,
        arguments: Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let mut arguments: CreateArgs = parse_json_object(arguments)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let zone = match arguments.time_zone.take() {
            Some(zone) => zone,
            None => system_zone().map_err(|error| invalid(&error))?,
        };
        let now = self.reminders.clock.now_ms();
        let local = crate::model::local(now, &zone).map_err(|error| invalid(&error))?;
        let first = match first::date(&arguments, &local)? {
            Ok(first) => first,
            Err(error) => return Ok(failure(&error)),
        };
        let (delayed, at) = (first.delayed, first.at);
        let new = NewReminder {
            text: arguments.text,
            at,
            time_zone: zone,
            repeat: arguments.repeat,
            days: arguments.days,
        };
        let id = Uuid::now_v7().to_string();
        let (done, said, names) = {
            let mut state = self.reminders.state.lock().await;
            let done = match &delayed {
                Some(at) => {
                    state
                        .create_at(new, at.timestamp(), now, id.clone())
                        .map(|mut text| {
                            text.push_str(COUNTED_FROM_NOW);
                            text
                        })
                }
                None => state.create(new, now, id.clone()),
            };
            let said = created_answer(&state, &id, now);
            let names = reminder_name(&state, &id);
            (done, said, names)
        };
        self.after(done, said, names, None).await
    }

    /// Lists the reminders.
    async fn list(
        &self,
        arguments: Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments: ListArgs = parse_json_object(arguments)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let now = self.reminders.clock.now_ms();
        let state = self.reminders.state.lock().await;
        Ok(listed(&state, &arguments, now).unwrap_or_else(|error| failure(&error)))
    }

    /// Changes a reminder, for the turn `turn`.
    async fn update(
        &self,
        arguments: Map<String, Value>,
        turn: Option<&str>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments: UpdateArgs = parse_json_object(arguments)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let now = self.reminders.clock.now_ms();
        // Read, counted and changed under one hold of the lock.
        let (done, said, names, counted) = {
            let mut state = self.reminders.state.lock().await;
            let Some(reminder) = state
                .reminders
                .iter()
                .find(|reminder| reminder.id == arguments.id)
            else {
                return Ok(failure(&RemindersError::Unknown(arguments.id)));
            };
            let shift = day_code::shift(&arguments.time).ok().flatten();
            let added = turn.zip(shift);
            if added.is_some_and(|(turn, by)| self.added.lock().holds(turn, &arguments.id, by)) {
                return Ok(failure(&RemindersError::AlreadyAdded));
            }
            let date = match retime::new_date(reminder, &arguments, now) {
                Ok(date) => date,
                Err(wrong) => return Ok(failure(&wrong)),
            };
            let (at, ends) = match date {
                NewDate::Kept => (None, None),
                NewDate::At(at) => (Some(at), None),
                NewDate::Counted(ends) => (Some(ends.datetime()), Some((ends, COUNTED_FROM_NOW))),
                NewDate::Shifted(ends) => {
                    (Some(ends.datetime()), Some((ends, COUNTED_FROM_ITS_END)))
                }
            };
            let change = Change {
                text: arguments.text,
                at,
                time_zone: arguments.time_zone,
                repeat: arguments.repeat,
                days: arguments.days,
            };
            let done = match ends {
                Some((ref ends, counted)) => state
                    .update_at(&arguments.id, change, ends.timestamp(), now)
                    .map(|mut text| {
                        text.push_str(counted);
                        text
                    }),
                None => state.update(&arguments.id, change, now),
            };
            if let Some((turn, by)) = added.filter(|_| done.is_ok()) {
                self.added.lock().record(turn, &arguments.id, by);
            }
            let said = noted_answer(&state, &arguments.id, now);
            let names = reminder_name(&state, &arguments.id);
            (done, said, names, ends.is_some())
        };
        // A timer counted again closes the notice it may have rung.
        self.after(done, said, names, counted.then_some(arguments.id))
            .await
    }

    /// Marks a reminder as done.
    async fn done(
        &self,
        arguments: Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments: IdArgs = parse_json_object(arguments)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let now = self.reminders.clock.now_ms();
        let done = {
            let mut state = self.reminders.state.lock().await;
            state.done(&arguments.id, now)
        };
        self.after(done, None, BTreeMap::new(), Some(arguments.id))
            .await
    }

    /// Postpones a reminder.
    async fn snooze(
        &self,
        arguments: Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments: SnoozeArgs = parse_json_object(arguments)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let now = self.reminders.clock.now_ms();
        let minutes = arguments.minutes.unwrap_or(SNOOZE_MINUTES);
        let (done, said, names) = {
            let mut state = self.reminders.state.lock().await;
            let done = state.snooze(&arguments.id, minutes, now);
            let said = noted_answer(&state, &arguments.id, now);
            let names = reminder_name(&state, &arguments.id);
            (done, said, names)
        };
        self.after(done, said, names, Some(arguments.id)).await
    }

    /// Deletes a reminder.
    async fn cancel(
        &self,
        arguments: Map<String, Value>,
        cancel: &CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments: IdArgs = parse_json_object(arguments)?;
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        let done = {
            let mut state = self.reminders.state.lock().await;
            state.cancel(&arguments.id)
        };
        self.after(done, None, BTreeMap::new(), Some(arguments.id))
            .await
    }

    /// Saves a change, `said` to the user, tells the scheduler, and closes the notice of a
    /// reminder the user answered or whose timer starts again.
    async fn after(
        &self,
        done: Result<String, RemindersError>,
        said: Option<Localized>,
        names: BTreeMap<String, String>,
        answered: Option<String>,
    ) -> Result<CallToolResponse, ErrorData> {
        let text = match done {
            Ok(text) => text,
            Err(error) => return Ok(failure(&error)),
        };
        let saved = self.reminders.save().await;
        self.reminders.reschedule();
        if let Some(id) = answered {
            self.reminders.clear(ring::tag(&id)).await;
        }
        match saved {
            Ok(()) => Ok(said_answer(text, said, names)),
            Err(error) => Ok(failure(&error)),
        }
    }
}

impl ServerHandler for RemindersServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools::list())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        let cancel = context.ct.clone();
        let Some(tool) = RemindersTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name.as_ref()),
                None,
            ));
        };
        let turn = context.meta.get(MCP_META_TURN_ID).and_then(Value::as_str);
        match tool {
            RemindersTool::Create => self.create(arguments, &cancel).await,
            RemindersTool::List => self.list(arguments, &cancel).await,
            RemindersTool::Update => self.update(arguments, turn, &cancel).await,
            RemindersTool::Done => self.done(arguments, &cancel).await,
            RemindersTool::Snooze => self.snooze(arguments, &cancel).await,
            RemindersTool::Cancel => self.cancel(arguments, &cancel).await,
        }
    }

    /// Starts the tasks that ring reminders, once the client's peer exists:
    /// its notices have no call to answer when they come due.
    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        if self.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let (sender, receiver) = mpsc::channel(NOTICES_KEPT);
        *self.reminders.notices.lock() = Some(sender.clone());
        let stop = self.stop.0.clone();
        tokio::spawn(ring::forward(receiver, context.peer, stop.clone()));
        tokio::spawn(ring::schedule(Arc::clone(&self.reminders), sender, stop));
    }
}

/// The reminders `arguments` ask for, as listed at `now`.
fn listed(
    state: &Store,
    arguments: &ListArgs,
    now: u64,
) -> Result<CallToolResponse, RemindersError> {
    let zone = system_zone()?;
    let today = crate::model::local(now, &zone)?.date();
    let days = Period::said(arguments.from.as_deref(), arguments.to.as_deref(), today);
    let bounds = days.map(|days| days.bounds(&zone)).transpose()?;
    let rings = state.wanted(arguments.text.as_deref(), bounds)?;
    let outside = bounds.map_or(Ok(0), |days| state.outside(days))?;
    let said = spoken::list(&rings, days, outside, now);
    Ok(said_answer(lines(&rings, now)?, said, names(&rings)))
}

/// The name of the reminder `id`, for the permission card and cross-turn
/// replay (ADR-0112, ADR-0184).
fn reminder_name(state: &Store, id: &str) -> BTreeMap<String, String> {
    state
        .reminders
        .iter()
        .find(|one| one.id == id)
        .map_or_default(|one| BTreeMap::from([(one.id.clone(), one.text.clone())]))
}

/// What Jarvis says of the reminder `id`, just changed.
fn noted_answer(state: &Store, id: &str, now: u64) -> Option<Localized> {
    let reminder = state.reminders.iter().find(|one| one.id == id)?;
    spoken::noted(reminder, &[], now)
}

/// What Jarvis says of the reminder `id`, just created, with another one like
/// it.
fn created_answer(state: &Store, id: &str, now: u64) -> Option<Localized> {
    let reminder = state.reminders.iter().find(|one| one.id == id)?;
    let beside = state.beside(reminder).ok()?;
    spoken::noted(reminder, &beside, now)
}

/// The tool result of a success, with what Jarvis `said` to the user in the
/// model's place, and the names of the reminders it lists for the card.
fn said_answer(
    text: String,
    said: Option<Localized>,
    names: BTreeMap<String, String>,
) -> CallToolResponse {
    let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
    let mut meta = Map::with_capacity(2);
    if let Some(Ok(said)) = said.map(serde_json::to_value) {
        meta.insert(MCP_META_ANSWER.to_owned(), said);
    }
    if !names.is_empty() {
        let names = names
            .into_iter()
            .map(|(id, name)| (id, Value::String(name)))
            .collect();
        meta.insert(MCP_META_NAMES.to_owned(), Value::Object(names));
    }
    if !meta.is_empty() {
        result.meta = Some(MetaObject(meta));
    }
    result.into()
}

/// The tool result of a refusal or a failure, which the model reads.
fn failure(error: &RemindersError) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into()
}

/// A cancelled call's error.
fn cancelled() -> ErrorData {
    ErrorData::internal_error("cancelled", None)
}

/// An argument error, as `invalid_params`.
fn invalid(error: &RemindersError) -> ErrorData {
    ErrorData::invalid_params(error.to_string(), None)
}

#[cfg(test)]
mod tests;
