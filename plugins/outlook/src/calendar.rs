//! Outlook Calendar's tools as the model gets them, and the Graph requests
//! they make (ADR-0238). None deletes an event.

use std::collections::BTreeMap;
use std::time::Duration;

use jarvis_protocol::{AccountAddress, ToolSpec};
use jiff::Timestamp;
use jiff::civil;
use jiff::tz::TimeZone;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::aliases::Aliases;
use crate::graph::{Graph, GraphError, Url};
use crate::names::{CREATE_EVENT, GET_EVENT, LIST_EVENTS, OutlookTool, UPDATE_EVENT};
use crate::tools::{SEND_LIMIT, never_left};

/// How many events a listing asks for when none is given: Graph's default page
/// (<https://learn.microsoft.com/en-us/graph/api/user-list-calendarview>).
const DEFAULT_EVENTS: u8 = 10;
/// The most events one listing gives.
const MAX_EVENTS: u8 = 25;
/// Seven days in milliseconds, the default window when `end` is omitted.
const SEVEN_DAYS_MS: i64 = 7 * 24 * 60 * 60 * 1_000;

/// How long a change may take before it is told unclear, as a mail's sending.
const CHANGE_LIMIT: Duration = SEND_LIMIT;

/// What the model reads of a change that may have been made.
pub(crate) const MAYBE_CHANGED: &str = "The change may have been made: Outlook Calendar did not \
     confirm it. List the events before trying again.";

/// What the list of events reads of each.
const LISTED: &str =
    "id,subject,start,end,isAllDay,location,organizer,attendees,isCancelled,bodyPreview";
/// What reading one event reads.
const READ: &str = "subject,start,end,isAllDay,location,organizer,attendees,isCancelled,body";

/// The calendar tools, in the order of `CALENDAR_OFFERED`.
pub(crate) fn specs() -> Vec<ToolSpec> {
    let text = |description: &str| json!({ "type": "string", "description": description });
    let people = |description: &str| json!({ "type": "array", "items": { "type": "string" }, "description": description });
    let spec = |name: &str, description: &str, input_schema: Value| ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema,
    };
    vec![
        spec(
            LIST_EVENTS,
            "Lists the user's Outlook calendar events between `start` and `end` (default: from \
             now for the next 7 days). Gives each event's id, subject, start, end, location, \
             organizer, attendees and extract. `more` is true when the range holds other events.",
            json!({
                "type": "object",
                "properties": {
                    "start": text("Start of the range in the user's local time, without offset, e.g. 2026-12-30T00:00:00."),
                    "end": text("End of the range in the user's local time, without offset, e.g. 2026-12-30T23:59:59."),
                    "count": { "type": "integer", "minimum": 1, "maximum": MAX_EVENTS },
                },
            }),
        ),
        spec(
            GET_EVENT,
            "Reads the full details of one Outlook calendar event, by its id. The id comes from \
             outlook_list_events: load and call it first. Never ask the user for an id.",
            json!({
                "type": "object",
                "properties": {
                    "eventId": text("The event's id, as outlook_list_events gave it."),
                },
                "required": ["eventId"],
            }),
        ),
        spec(
            CREATE_EVENT,
            "Creates an event in the user's Outlook calendar. The user confirms on a card before \
             it is created.",
            json!({
                "type": "object",
                "properties": {
                    "subject": text("The event's title."),
                    "start": text("Start in the user's local time, without offset, e.g. 2026-12-30T14:00:00."),
                    "end": text("End in the user's local time, without offset, e.g. 2026-12-30T15:00:00."),
                    "location": text("Where the event takes place."),
                    "body": text("Notes or description, plain text, no Markdown."),
                    "attendees": people("The invited people's e-mail addresses."),
                },
                "required": ["subject", "start", "end"],
            }),
        ),
        spec(
            UPDATE_EVENT,
            "Changes an existing event in the user's Outlook calendar, by its id. Give only the \
             fields to change; a new time needs both `start` and `end`. The guests cannot be \
             changed. The id comes from outlook_list_events: load and call it first. \
             Never ask the user for an id. The user confirms on a card before it is changed.",
            json!({
                "type": "object",
                "properties": {
                    "eventId": text("The event's id, as outlook_list_events gave it."),
                    "subject": text("The new title."),
                    "start": text("New start in the user's local time, without offset."),
                    "end": text("New end in the user's local time, without offset."),
                    "location": text("The new location."),
                    "body": text("Notes that replace the current ones, plain text, no Markdown."),
                },
                "required": ["eventId"],
            }),
        ),
    ]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    start: Option<String>,
    end: Option<String>,
    count: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Read {
    event_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    subject: String,
    start: String,
    end: String,
    location: Option<String>,
    body: Option<String>,
    #[serde(default)]
    attendees: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Update {
    event_id: String,
    subject: Option<String>,
    start: Option<String>,
    end: Option<String>,
    location: Option<String>,
    body: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewEvent {
    subject: String,
    start: GraphDateTime,
    end: GraphDateTime,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<Location>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<Body>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    attendees: Vec<Attendee>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EventPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<GraphDateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<GraphDateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<Location>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<Body>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct GraphDateTime {
    date_time: String,
    time_zone: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    display_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    content_type: &'static str,
    content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Attendee {
    email_address: Address,
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Serialize)]
struct Address {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    address: String,
}

/// Why a call gave nothing, in words the model reads.
pub(crate) type Refusal = String;

fn arguments<T: DeserializeOwned>(arguments: &Value) -> Result<T, Refusal> {
    // serde's message is left out: it quotes the value, and the guard on
    // made-up addresses reads tool results as a source.
    T::deserialize(arguments).map_err(|_quotes_the_value| {
        "Nothing was done: an argument is missing, unknown or of the wrong type.".to_owned()
    })
}

/// What a call gave.
pub(crate) struct Done {
    /// What the model reads.
    pub(crate) text: String,
    /// The events listed or read, by the id given for each, so that the card
    /// of a change names its event (ADR-0239).
    pub(crate) names: Option<BTreeMap<String, String>>,
}

impl From<String> for Done {
    fn from(text: String) -> Self {
        Self { text, names: None }
    }
}

/// Runs the calendar tool `name` with what the model gave. `zone` is the
/// user's: the model reads and writes local times.
pub(crate) async fn run(
    graph: &Graph,
    aliases: &Aliases,
    zone: &TimeZone,
    tool: OutlookTool,
    given: &Value,
) -> Result<Done, Refusal> {
    match tool {
        OutlookTool::ListEvents => list(graph, aliases, zone, &arguments(given)?).await,
        OutlookTool::GetEvent => read(graph, aliases, zone, &arguments(given)?).await,
        OutlookTool::CreateEvent => create(graph, aliases, zone, arguments(given)?).await,
        OutlookTool::UpdateEvent => update(graph, aliases, zone, arguments(given)?)
            .await
            .map(Done::from),
        OutlookTool::SearchMessages
        | OutlookTool::GetMessage
        | OutlookTool::CreateDraft
        | OutlookTool::SendMessage => Err(format!(
            "Nothing was done: there is no tool `{}`.",
            tool.name()
        )),
    }
}

fn address(graph: &Graph, segments: &[&str]) -> Result<Url, Refusal> {
    graph
        .address(segments)
        .ok_or_else(|| "Nothing was done: this is not an id of an event.".to_owned())
}

/// A local date and time of the user's, or one with its offset.
fn parse_instant(field: &str, text: &str, zone: &TimeZone) -> Result<Timestamp, Refusal> {
    let text = text.trim();
    text.parse::<Timestamp>()
        .ok()
        .or_else(|| {
            // A date alone would read as its midnight.
            let local: civil::DateTime = text.contains(['T', ' ']).then(|| text.parse().ok())??;
            zone.to_timestamp(local).ok()
        })
        .ok_or_else(|| {
            format!(
                "Nothing was done: `{field}` must be a date and time such as 2026-12-30T14:00:00."
            )
        })
}

fn add_seven_days(start: Timestamp) -> Result<Timestamp, Refusal> {
    start
        .as_millisecond()
        .checked_add(SEVEN_DAYS_MS)
        .and_then(|ms| Timestamp::from_millisecond(ms).ok())
        .ok_or_else(|| "Nothing was done: `start` is out of range.".to_owned())
}

fn range(
    start: Option<&str>,
    end: Option<&str>,
    zone: &TimeZone,
) -> Result<(Timestamp, Timestamp), Refusal> {
    let (from, to) = match (start, end) {
        (None, None) => {
            let now = Timestamp::now();
            (now, add_seven_days(now)?)
        }
        (Some(start), None) => {
            let from = parse_instant("start", start, zone)?;
            (from, add_seven_days(from)?)
        }
        (None, Some(_)) => {
            return Err("Nothing was done: give `start` when giving `end`.".to_owned());
        }
        (Some(start), Some(end)) => (
            parse_instant("start", start, zone)?,
            parse_instant("end", end, zone)?,
        ),
    };
    if to <= from {
        return Err("Nothing was done: `end` must be after `start`.".to_owned());
    }
    Ok((from, to))
}

fn query_time(instant: Timestamp) -> String {
    instant
        .round(jiff::Unit::Second)
        .unwrap_or(instant)
        .to_string()
}

fn graph_time(instant: Timestamp) -> GraphDateTime {
    let iso = query_time(instant);
    GraphDateTime {
        date_time: iso.strip_suffix('Z').unwrap_or(&iso).to_owned(),
        time_zone: "UTC",
    }
}

/// The attendees of `given`. A refusal names the position and never the value,
/// which would then count as an address a tool gave.
fn attendees(given: &[String]) -> Result<Vec<Attendee>, Refusal> {
    given
        .iter()
        .enumerate()
        .map(|(index, text)| {
            attendee(text).ok_or_else(|| {
                format!(
                    "Nothing was done: item {} of `attendees` is not one e-mail address.",
                    index + 1
                )
            })
        })
        .collect()
}

/// One person, as an address or as « Alex <alex@example.com> ».
fn attendee(text: &str) -> Option<Attendee> {
    let text = text.trim();
    let (name, address) = match text
        .strip_suffix('>')
        .and_then(|text| text.rsplit_once('<'))
    {
        Some((name, address)) => (name.trim(), address),
        None => ("", text),
    };
    let name = if name.trim_matches(['\'', '"']).eq_ignore_ascii_case(address) {
        ""
    } else {
        name
    };
    if name.contains(['<', '>', '@']) {
        return None;
    }
    AccountAddress::parse(address)?;
    Some(Attendee {
        email_address: Address {
            name: (!name.is_empty()).then(|| name.to_owned()),
            address: address.to_owned(),
        },
        kind: "required",
    })
}

async fn list(
    graph: &Graph,
    aliases: &Aliases,
    zone: &TimeZone,
    list: &List,
) -> Result<Done, Refusal> {
    let (from, to) = range(list.start.as_deref(), list.end.as_deref(), zone)?;
    let top = list.count.unwrap_or(DEFAULT_EVENTS).clamp(1, MAX_EVENTS);
    let mut url = address(graph, &["me", "calendarView"])?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("startDateTime", &query_time(from));
        pairs.append_pair("endDateTime", &query_time(to));
        pairs.append_pair("$select", LISTED);
        pairs.append_pair("$orderby", "start/dateTime");
        pairs.append_pair("$top", &top.to_string());
    }
    let answer = graph
        .send(|http| http.get(url.clone()))
        .await
        .map_err(|err| said(&err))?;
    let Some(found) = answer["value"].as_array() else {
        return Err("Outlook Calendar gave an answer Jarvis cannot read.".to_owned());
    };
    let mut names = BTreeMap::new();
    let events: Vec<Value> = found
        .iter()
        .map(|event| {
            let id = event["id"].as_str().map(|id| aliases.of(id));
            let (start, end) = times(event, zone);
            if let Some((id, name)) = id.as_ref().zip(name_of(event, &start)) {
                // A copy: the listing keeps the id too.
                names.insert(id.clone(), name);
            }
            json!({
                "id": id,
                "subject": event["subject"],
                "start": start,
                "end": end,
                "allDay": event["isAllDay"] == Value::Bool(true),
                "location": location_name(&event["location"]),
                "organizer": person(&event["organizer"]),
                "attendees": people(&event["attendees"]),
                "cancelled": event["isCancelled"] == Value::Bool(true),
                "extract": event["bodyPreview"],
            })
        })
        .collect();
    let more = answer["@odata.nextLink"].is_string();
    Ok(Done {
        text: json!({ "events": events, "more": more }).to_string(),
        names: Some(names),
    })
}

async fn read(
    graph: &Graph,
    aliases: &Aliases,
    zone: &TimeZone,
    read: &Read,
) -> Result<Done, Refusal> {
    let graph_id = aliases.graph_id(&read.event_id).ok_or_else(|| {
        "Nothing was done: list the events with outlook_list_events, then use an id it gave."
            .to_owned()
    })?;
    let mut url = address(graph, &["me", "events", &graph_id])?;
    url.query_pairs_mut().append_pair("$select", READ);
    let event = graph
        .send(|http| {
            http.get(url.clone())
                .header("Prefer", "outlook.body-content-type=\"text\"")
        })
        .await
        .map_err(|err| said(&err))?;
    let (start, end) = times(&event, zone);
    let names = name_of(&event, &start)
        // A copy: the names own their ids.
        .map(|name| BTreeMap::from([(read.event_id.clone(), name)]));
    let text = json!({
        "id": read.event_id,
        "subject": event["subject"],
        "start": start,
        "end": end,
        "allDay": event["isAllDay"] == Value::Bool(true),
        "location": location_name(&event["location"]),
        "organizer": person(&event["organizer"]),
        "attendees": people(&event["attendees"]),
        "cancelled": event["isCancelled"] == Value::Bool(true),
        "body": event["body"]["content"],
    })
    .to_string();
    Ok(Done { text, names })
}

async fn create(
    graph: &Graph,
    aliases: &Aliases,
    zone: &TimeZone,
    create: Create,
) -> Result<Done, Refusal> {
    if create.subject.trim().is_empty() {
        return Err("Nothing was done: `subject` cannot be empty.".to_owned());
    }
    let from = parse_instant("start", &create.start, zone)?;
    let to = parse_instant("end", &create.end, zone)?;
    if to <= from {
        return Err("Nothing was done: `end` must be after `start`.".to_owned());
    }
    let event = NewEvent {
        subject: create.subject,
        start: graph_time(from),
        end: graph_time(to),
        location: create
            .location
            .map(|display_name| Location { display_name }),
        body: create.body.map(|content| Body {
            content_type: "Text",
            content,
        }),
        attendees: attendees(&create.attendees)?,
    };
    let url = address(graph, &["me", "events"])?;
    // The status says the event is created: a lost body must not ask for a second.
    let sent = Instant::now();
    let response = graph
        .change(|http| http.post(url.clone()).json(&event), CHANGE_LIMIT)
        .await
        .map_err(|err| said_of_change(&err))?;
    // The body has what is left of the same limit.
    let left = CHANGE_LIMIT.saturating_sub(sent.elapsed());
    let id = tokio::time::timeout(left, response.json::<Value>())
        .await
        .ok()
        .and_then(Result::ok)
        .and_then(|value| value["id"].as_str().map(|id| aliases.of(id)));
    let Some(id) = id else {
        return Ok(Done::from(
            "The event is created in the user's Outlook calendar.".to_owned(),
        ));
    };
    // So that a change asked in the same request names it too.
    let names = card_name(&event.subject, Some(&local(from, zone)))
        // A copy: the names own their ids.
        .map(|name| BTreeMap::from([(id.clone(), name)]));
    Ok(Done {
        text: json!({ "status": "created", "id": id }).to_string(),
        names,
    })
}

async fn update(
    graph: &Graph,
    aliases: &Aliases,
    zone: &TimeZone,
    update: Update,
) -> Result<String, Refusal> {
    let graph_id = aliases.graph_id(&update.event_id).ok_or_else(|| {
        "Nothing was done: list the events with outlook_list_events, then use an id it gave."
            .to_owned()
    })?;
    if update.subject.is_none()
        && update.start.is_none()
        && update.end.is_none()
        && update.location.is_none()
        && update.body.is_none()
    {
        return Err("Nothing was done: give at least one field to change.".to_owned());
    }
    if update
        .subject
        .as_deref()
        .is_some_and(|subject| subject.trim().is_empty())
    {
        return Err("Nothing was done: `subject` cannot be empty.".to_owned());
    }
    // Graph keeps the bound not given, which would change the event's length.
    if update.start.is_some() != update.end.is_some() {
        return Err("Nothing was done: give both `start` and `end` to move an event.".to_owned());
    }
    let from = update
        .start
        .as_deref()
        .map(|text| parse_instant("start", text, zone))
        .transpose()?;
    let to = update
        .end
        .as_deref()
        .map(|text| parse_instant("end", text, zone))
        .transpose()?;
    if let (Some(from), Some(to)) = (from, to)
        && to <= from
    {
        return Err("Nothing was done: `end` must be after `start`.".to_owned());
    }
    let patch = EventPatch {
        subject: update.subject,
        start: from.map(graph_time),
        end: to.map(graph_time),
        location: update
            .location
            .map(|display_name| Location { display_name }),
        body: update.body.map(|content| Body {
            content_type: "Text",
            content,
        }),
    };
    let url = address(graph, &["me", "events", &graph_id])?;
    if patch.body.is_some() {
        keeps_its_join_link(graph, &url).await?;
    }
    graph
        .change(|http| http.patch(url.clone()).json(&patch), CHANGE_LIMIT)
        .await
        .map_err(|err| said_of_change(&err))?;
    Ok("The event is updated in the user's Outlook calendar.".to_owned())
}

/// Refuses new notes for an online meeting: its join link is part of the
/// notes, and replacing them turns the meeting off
/// (<https://learn.microsoft.com/en-us/graph/api/event-update>).
async fn keeps_its_join_link(graph: &Graph, event: &Url) -> Result<(), Refusal> {
    // A copy: the change uses the address without this query.
    let mut url = event.clone();
    url.query_pairs_mut()
        .append_pair("$select", "isOnlineMeeting");
    let event = graph
        .send(|http| http.get(url.clone()))
        .await
        .map_err(|err| said(&err))?;
    if event["isOnlineMeeting"] == Value::Bool(true) {
        return Err(
            "Nothing was changed: the notes of an online meeting hold its join link. \
             The user edits them in Outlook."
                .to_owned(),
        );
    }
    Ok(())
}

/// Graph's `start` and `end` of `event`, in the user's `zone`; an all-day
/// event gives its first and last days.
fn times(event: &Value, zone: &TimeZone) -> (Value, Value) {
    let all_day = event["isAllDay"] == Value::Bool(true);
    let time = |field: &str, is_end: bool| {
        let value = &event[field];
        let Some(text) = value["dateTime"].as_str() else {
            return Value::Null;
        };
        let utc = value["timeZone"].as_str() == Some("UTC");
        let read = utc.then(|| text.parse::<civil::DateTime>().ok()).flatten();
        let said = read.and_then(|time| {
            if all_day {
                day(time, zone, is_end)
            } else {
                let instant = TimeZone::UTC.to_timestamp(time).ok()?;
                Some(local(instant, zone))
            }
        });
        said.map_or_else(
            || json!({ "dateTime": text, "timeZone": value["timeZone"] }),
            Value::String,
        )
    };
    (time("start", false), time("end", true))
}

/// The day of an all-day bound: its date when it is a midnight as written,
/// else the midnight of the user's `zone` nearest to it. The end is the
/// midnight after the last day.
fn day(time: civil::DateTime, zone: &TimeZone, is_end: bool) -> Option<String> {
    let midnight = if time.time() == civil::Time::midnight() {
        time
    } else {
        let instant = TimeZone::UTC.to_timestamp(time).ok()?;
        // A copy of the zone: the zoned time owns it.
        let there = instant.to_zoned_datetime(zone.clone()).datetime();
        there.checked_add(jiff::Span::new().hours(12)).ok()?
    };
    let date = midnight.date();
    let date = if is_end { date.yesterday().ok()? } else { date };
    Some(date.to_string())
}

fn local(instant: Timestamp, zone: &TimeZone) -> String {
    instant
        // A copy of the zone: the zoned time owns it.
        .to_zoned_datetime(zone.clone())
        .strftime("%Y-%m-%dT%H:%M:%S%:z")
        .to_string()
}

/// How a card names `event`: its subject and when it starts.
fn name_of(event: &Value, start: &Value) -> Option<String> {
    card_name(event["subject"].as_str()?, start.as_str())
}

/// A card's name of an event. Who invites writes the subject: it is cleaned as
/// any name a server gives (ADR-0239).
fn card_name(subject: &str, start: Option<&str>) -> Option<String> {
    let subject = jarvis_protocol::connection::cleaned(subject)?;
    Some(match start {
        Some(start) => {
            let start: String = start.chars().take(16).collect();
            format!("{subject} ({})", start.replace('T', " "))
        }
        None => subject,
    })
}

fn location_name(location: &Value) -> Option<&str> {
    location["displayName"]
        .as_str()
        .filter(|name| !name.trim().is_empty())
}

fn person(recipient: &Value) -> Option<String> {
    let address = &recipient["emailAddress"];
    match (address["name"].as_str(), address["address"].as_str()) {
        (Some(name), Some(address)) if name != address => Some(format!("{name} <{address}>")),
        (_, Some(address)) => Some(address.to_owned()),
        (name, None) => name.map(str::to_owned),
    }
}

fn people(recipients: &Value) -> Vec<String> {
    recipients
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(person)
        .collect()
}

/// What the model reads of a failed change: without a clear refusal, the
/// event may be written and its guests mailed, so a retry would do it twice.
fn said_of_change(err: &GraphError) -> Refusal {
    if never_left(err) {
        return said(err);
    }
    tracing::warn!(error = %err, "an Outlook Calendar change got no clear answer");
    MAYBE_CHANGED.to_owned()
}

/// What the model reads of a failed request.
fn said(err: &GraphError) -> Refusal {
    match err {
        GraphError::NoAnswer => {
            tracing::warn!(error = %err, "an Outlook Calendar request failed");
            "Outlook Calendar could not be reached.".to_owned()
        }
        GraphError::Status(status) => {
            tracing::warn!(error = %err, "an Outlook Calendar request failed");
            format!(
                "Outlook Calendar refused the request (status {}).",
                status.as_u16()
            )
        }
    }
}

#[cfg(test)]
mod tests;
