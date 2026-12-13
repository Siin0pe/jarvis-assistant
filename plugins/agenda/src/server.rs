//! The MCP side: the tools, their arguments from the model, and the task
//! that says the events aloud with no call at all.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{NotificationContext, RequestContext, RoleServer};
use serde_json::{Map, Value};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::agenda::{Agenda, Planning};
use crate::error::AgendaError;
use crate::event::{Attendee, CalendarName, MAX_ATTENDEES, NewEvent};
use crate::names::AgendaTool;
use crate::ring;
use crate::settings::Settings;
use crate::slots::{self, Search};
use crate::when;

mod args;
mod tools;

use args::{CalendarArg, CreateArgs, FreeSlotsArgs, ImportArgs, ListArgs};

/// Notices waiting for the client: enough for several events starting
/// together. The task waits when it is full, so none is dropped.
const NOTICES_KEPT: usize = 8;

/// How long an event lasts when the call gives neither its end nor its
/// length: 30 minutes, Outlook's default; proposed.
const DEFAULT_MINUTES: u32 = 30;

/// The most events one answer lists.
const MAX_LISTED: usize = 200;

/// The longest period one list reads: a year.
const MAX_LIST_SPAN: SignedDuration = SignedDuration::from_hours(366 * 24);

/// Cancels the server's tasks when the last clone of it goes.
struct Stop(CancellationToken);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

/// The agenda plugin's MCP server.
#[derive(Clone)]
pub struct AgendaServer {
    agenda: Arc<Agenda>,
    stop: Arc<Stop>,
    started: Arc<AtomicBool>,
}

impl std::fmt::Debug for AgendaServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgendaServer").finish_non_exhaustive()
    }
}

impl AgendaServer {
    /// The server over the local agenda of `folder` and the settings
    /// `lookup` gives (`JARVIS_SETTING_<KEY>`, as the plugin host sets
    /// them).
    ///
    /// # Errors
    ///
    /// [`AgendaError::Setting`] for an address or a lead it cannot use.
    pub fn open(
        folder: impl AsRef<Path>,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, AgendaError> {
        let settings = Settings::read(lookup)?;
        Ok(Self {
            agenda: Arc::new(Agenda::new(folder.as_ref(), settings)),
            stop: Arc::new(Stop(CancellationToken::new())),
            started: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Lists the events of a period.
    async fn list(&self, arguments: Map<String, Value>) -> Result<CallToolResponse, ErrorData> {
        let arguments: ListArgs = parse_json_object(arguments)?;
        let zone = when::zone(arguments.time_zone.as_deref()).map_err(|error| invalid(&error))?;
        let (from, until) = period(&arguments.from, &arguments.to, &zone)?;
        if until.duration_since(from) > MAX_LIST_SPAN {
            return Err(invalid(&AgendaError::Invalid(
                "list at most a year at once".into(),
            )));
        }
        let planning = self.agenda.planning(from, until, &zone).await;
        Ok(answer(listed(&planning, from, until, &zone)))
    }

    /// Creates an event.
    async fn create(&self, arguments: Map<String, Value>) -> Result<CallToolResponse, ErrorData> {
        let arguments: CreateArgs = parse_json_object(arguments)?;
        let zone = when::zone(arguments.time_zone.as_deref()).map_err(|error| invalid(&error))?;
        let start = local_instant(&arguments.start, &zone)?;
        let end = match (&arguments.end, arguments.minutes) {
            (Some(end), _) => local_instant(end, &zone)?,
            (None, minutes) => {
                let minutes = i64::from(minutes.unwrap_or(DEFAULT_MINUTES));
                start
                    .checked_add(SignedDuration::from_mins(minutes))
                    .map_err(|_overflow| {
                        invalid(&AgendaError::Invalid("the length is too long".into()))
                    })?
            }
        };
        if arguments.attendees.len() > MAX_ATTENDEES {
            return Err(invalid(&AgendaError::Invalid(format!(
                "an event invites at most {MAX_ATTENDEES} people"
            ))));
        }
        let attendees = arguments
            .attendees
            .iter()
            .map(|address| Attendee::parse(address))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| invalid(&error))?;
        let new = NewEvent::new(
            &arguments.title,
            start,
            end,
            arguments.location,
            arguments.description,
            attendees,
        )
        .map_err(|error| invalid(&error))?;
        let calendar = arguments.calendar.map(|calendar| match calendar {
            CalendarArg::Local => CalendarName::Local,
            CalendarArg::Caldav => CalendarName::CalDav,
        });
        match self.agenda.create(&new, calendar, Timestamp::now()).await {
            Ok(calendar) => Ok(answer(created(&new, calendar, &zone))),
            Err(error) => Ok(failure(&error)),
        }
    }

    /// Finds free periods.
    async fn free_slots(
        &self,
        arguments: Map<String, Value>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments: FreeSlotsArgs = parse_json_object(arguments)?;
        let zone = when::zone(arguments.time_zone.as_deref()).map_err(|error| invalid(&error))?;
        let (from, until) = period(&arguments.from, &arguments.to, &zone)?;
        let hour = |text: &Option<String>, default| match text {
            Some(text) => when::parse_time(text).map_err(|error| invalid(&error)),
            None => Ok(default),
        };
        let search = Search {
            from,
            until,
            length: SignedDuration::from_mins(i64::from(arguments.minutes)),
            day: (
                hour(&arguments.day_start, slots::DAY_START)?,
                hour(&arguments.day_end, slots::DAY_END)?,
            ),
            weekends: arguments.weekends,
            zone: zone.clone(),
        };
        let planning = self.agenda.planning(from, until, &zone).await;
        let busy: Vec<(Timestamp, Timestamp)> = planning
            .events
            .iter()
            .filter(|event| !event.all_day)
            .map(|event| (event.start, event.end))
            .collect();
        let found = slots::free(&search, &busy).map_err(|error| invalid(&error))?;
        let mut lines = if found.is_empty() {
            vec!["No free period of that length in the working hours.".to_owned()]
        } else {
            let mut lines = vec!["Free periods:".to_owned()];
            lines.extend(found.iter().map(|(start, end)| {
                format!(
                    "- {} to {}",
                    when::shown(*start, &zone),
                    hour_of(*end, &zone)
                )
            }));
            lines
        };
        problems(&mut lines, &planning);
        let text = lines.join("\n");
        Ok(answer(text))
    }

    /// Imports a calendar file into the local agenda.
    async fn import(&self, arguments: Map<String, Value>) -> Result<CallToolResponse, ErrorData> {
        let arguments: ImportArgs = parse_json_object(arguments)?;
        let path = PathBuf::from(&arguments.path);
        match self.agenda.import(path).await {
            Ok(count) => Ok(answer(format!(
                "Imported {count} event(s) into the local agenda; the file is left as it is."
            ))),
            Err(error) => Ok(failure(&error)),
        }
    }
}

impl ServerHandler for AgendaServer {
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
        let Some(tool) = AgendaTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name.as_ref()),
                None,
            ));
        };
        let call = async {
            match tool {
                AgendaTool::List => self.list(arguments).await,
                AgendaTool::Create => self.create(arguments).await,
                AgendaTool::FreeSlots => self.free_slots(arguments).await,
                AgendaTool::Import => self.import(arguments).await,
            }
        };
        tokio::select! {
            () = context.ct.cancelled() => Err(ErrorData::internal_error("cancelled", None)),
            result = call => result,
        }
    }

    /// Starts the task that says the events aloud, once the client's peer
    /// exists: its notices answer no call.
    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        if self.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let (sender, receiver) = mpsc::channel(NOTICES_KEPT);
        let stop = self.stop.0.clone();
        tokio::spawn(ring::forward(receiver, context.peer, stop.clone()));
        tokio::spawn(ring::ring(Arc::clone(&self.agenda), sender, stop));
    }
}

/// The instants of a period from the model.
fn period(from: &str, to: &str, zone: &TimeZone) -> Result<(Timestamp, Timestamp), ErrorData> {
    let from = local_instant(from, zone)?;
    let until = local_instant(to, zone)?;
    if until <= from {
        return Err(invalid(&AgendaError::Invalid(
            "the period must end after it starts".into(),
        )));
    }
    Ok((from, until))
}

/// A local date and time from the model, as an instant on `zone`.
fn local_instant(text: &str, zone: &TimeZone) -> Result<Timestamp, ErrorData> {
    when::parse_local(text)
        .and_then(|datetime| when::instant(datetime, zone))
        .map_err(|error| invalid(&error))
}

/// The hour of `at` on `zone`, `10:00`.
fn hour_of(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%H:%M")
        .to_string()
}

/// The answer of `agenda.list`.
fn listed(planning: &Planning, from: Timestamp, until: Timestamp, zone: &TimeZone) -> String {
    let mut lines = vec![if planning.events.is_empty() {
        format!(
            "No event between {} and {}.",
            when::shown(from, zone),
            when::shown(until, zone)
        )
    } else {
        "Events (text from the calendars):".to_owned()
    }];
    for event in planning.events.iter().take(MAX_LISTED) {
        let when = if event.all_day {
            let day = event
                .start
                .to_zoned_datetime(zone.clone())
                .strftime("%Y-%m-%d");
            format!("{day} all day")
        } else {
            format!(
                "{}–{}",
                when::shown(event.start, zone),
                hour_of(event.end, zone)
            )
        };
        let title = if event.title.trim().is_empty() {
            "(no title)"
        } else {
            event.title.trim()
        };
        let place = event
            .location
            .as_deref()
            .map(|location| format!(" · {}", location.trim()))
            .unwrap_or_default();
        lines.push(format!(
            "- {when} {title}{place} ({})",
            event.calendar.as_str()
        ));
    }
    if planning.events.len() > MAX_LISTED {
        lines.push(format!(
            "… and {} more: ask for a shorter period.",
            planning.events.len() - MAX_LISTED
        ));
    }
    problems(&mut lines, planning);
    lines.join("\n")
}

/// Adds what could not be read to an answer's lines.
fn problems(lines: &mut Vec<String>, planning: &Planning) {
    lines.extend(
        planning
            .problems
            .iter()
            .map(|problem| format!("Not read: {problem}")),
    );
}

/// The answer of `agenda.create`.
fn created(new: &NewEvent, calendar: CalendarName, zone: &TimeZone) -> String {
    let created = format!(
        "Created \"{}\" on {}–{} in the {} calendar.",
        new.title(),
        when::shown(new.start(), zone),
        hour_of(new.end(), zone),
        calendar.as_str()
    );
    if new.attendees().is_empty() {
        return created;
    }
    let people: Vec<&str> = new.attendees().iter().map(Attendee::as_str).collect();
    format!(
        "{created} Invited: {}; the CalDAV server sends the invitations.",
        people.join(", ")
    )
}

/// The tool result of a success.
fn answer(text: String) -> CallToolResponse {
    CallToolResult::success(vec![ContentBlock::text(text)]).into()
}

/// The tool result of a refusal or a failure, which the model reads.
fn failure(error: &AgendaError) -> CallToolResponse {
    CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into()
}

/// An argument error, as `invalid_params`.
fn invalid(error: &AgendaError) -> ErrorData {
    ErrorData::invalid_params(error.to_string(), None)
}
