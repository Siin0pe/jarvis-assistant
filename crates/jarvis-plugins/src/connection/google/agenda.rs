//! Reads the nearest upcoming event from Google Agenda's `list_events` tool
//! without the model and builds its line under the clock (ADR-0210). Only
//! timed events that have not started yet, within the next 7 days, titled,
//! neither cancelled nor declined by the user are kept; titles are cleaned
//! for display and never logged.

use jarvis_protocol::{HomeLine, HomeLineRequest, Localized, Timestamp};
use rmcp::model::CallToolResult;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::session::HomeLineReader;

/// The Google Agenda MCP tool called in the background when set to « Toujours ».
pub(crate) const LIST_EVENTS: &str = "list_events";

/// Seven days, in milliseconds: matches the default `endTime` window of
/// Google's `list_events` (`+7 days`,
/// <https://developers.google.com/workspace/calendar/api/v3/reference/mcp/tools_list/list_events>).
const SEVEN_DAYS_MS: u64 = 7 * 24 * 60 * 60 * 1_000;

/// Google Agenda's home-line reader, plugged into its
/// [`RegisteredServer`](crate::RegisteredServer).
pub(super) const READER: HomeLineReader = HomeLineReader { request, extract };

/// Google Agenda's home-line reader, for wiring a test server like Google Agenda.
#[must_use]
pub fn google_agenda_home_line() -> HomeLineReader {
    READER
}

/// The `list_events` call run when the user set the whole tool to « Toujours ».
/// `startTime` defaults to now and `endTime` to +7 days on Google's server.
fn request() -> HomeLineRequest {
    HomeLineRequest {
        tool: LIST_EVENTS,
        arguments: json!({ "orderBy": "startTime" }),
    }
}

/// The response of Google Agenda's `list_events`, keeping only the fields
/// Jarvis reads (unknown fields from Google's schema are ignored).
#[derive(Deserialize)]
struct ListEventsResponse {
    events: Option<Vec<Value>>,
}

#[derive(Deserialize)]
struct RawEvent {
    summary: Option<String>,
    status: Option<String>,
    start: Option<RawStart>,
    attendees: Option<Vec<RawAttendee>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawStart {
    Object {
        #[serde(rename = "dateTime")]
        date_time: Option<String>,
    },
    Text(String),
}

#[derive(Deserialize)]
struct RawAttendee {
    #[serde(rename = "self")]
    is_self: Option<bool>,
    #[serde(rename = "responseStatus")]
    response_status: Option<String>,
}

/// Picks the earliest qualifying event still to start after `now`, within 7
/// days, from `list_events`'s `structuredContent`, as the line under the
/// clock; `Ok(None)` when nothing qualifies.
///
/// # Errors
///
/// Why the answer cannot be read (an error result, or no readable events),
/// without any of its content.
pub(crate) fn extract(
    result: &CallToolResult,
    now: Timestamp,
) -> Result<Option<HomeLine>, &'static str> {
    if result.is_error.unwrap_or(false) {
        return Err("the server answered an error");
    }
    let Some(structured) = result.structured_content.as_ref() else {
        return Err("the answer has no structured content");
    };
    let Ok(response) = ListEventsResponse::deserialize(structured) else {
        return Err("the answer's events cannot be read");
    };
    let now_ms = now.get();
    let latest_ms = now_ms.saturating_add(SEVEN_DAYS_MS);
    Ok(response
        .events
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw| parse_event(raw, now, latest_ms))
        .min_by_key(|line| line.until_ms.map(Timestamp::get)))
}

fn parse_event(raw: Value, now: Timestamp, latest_ms: u64) -> Option<HomeLine> {
    let event: RawEvent = serde_json::from_value(raw).ok()?;
    if event
        .status
        .as_deref()
        .is_some_and(|status| status.eq_ignore_ascii_case("cancelled"))
    {
        return None;
    }
    if event.attendees.is_some_and(|attendees| {
        attendees.iter().any(|attendee| {
            attendee.is_self == Some(true)
                && attendee
                    .response_status
                    .as_deref()
                    .is_some_and(|status| status.eq_ignore_ascii_case("declined"))
        })
    }) {
        return None;
    }
    let title = jarvis_protocol::connection::cleaned(event.summary.as_deref()?)?;
    let at_ms = parse_start(event.start?)?;
    if at_ms <= now.get() || at_ms > latest_ms {
        return None;
    }
    let at = Timestamp::new(at_ms);
    Some(HomeLine {
        lead: lead_of(at, now).map(Localized::new),
        text: Localized::new(title),
        until_ms: Some(at),
        open: None,
    })
}

/// The time of `at_ms` in the system's time zone: the hour alone when it is
/// today at `now`, with the day otherwise.
fn lead_of(at_ms: Timestamp, now: Timestamp) -> Option<String> {
    let at = local(at_ms)?;
    let now = local(now)?;
    let format = if at.date() == now.date() {
        "%H:%M"
    } else {
        "%d/%m %H:%M"
    };
    Some(at.strftime(format).to_string())
}

fn local(ms: Timestamp) -> Option<jiff::ZonedDateTime> {
    let ms = i64::try_from(ms.get()).ok()?;
    jiff::Timestamp::from_millisecond(ms)
        .ok()
        .map(|time| time.to_zoned_datetime(jiff::tz::TimeZone::system()))
}

/// Parses an RFC 3339 instant with time and offset; all-day `date` values
/// (`YYYY-MM-DD`) carry no `dateTime` and return `None`.
fn parse_start(start: RawStart) -> Option<u64> {
    let text = match start {
        RawStart::Object { date_time } => date_time?,
        RawStart::Text(text) => text,
    };
    let instant: jiff::Timestamp = text.parse().ok()?;
    u64::try_from(instant.as_millisecond()).ok()
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{HomeLine, Localized};

    use super::{CallToolResult, Timestamp, Value, extract, json, lead_of, request};

    fn ms(iso: &str) -> u64 {
        let Ok(instant) = iso.parse::<jiff::Timestamp>() else {
            panic!("valid timestamp: {iso}");
        };
        let Ok(ms) = u64::try_from(instant.as_millisecond()) else {
            panic!("timestamp after epoch: {iso}");
        };
        ms
    }

    fn line(at: &str, title: &str, now: Timestamp) -> HomeLine {
        let at = Timestamp::new(ms(at));
        HomeLine {
            lead: lead_of(at, now).map(Localized::new),
            text: Localized::new(title),
            until_ms: Some(at),
            open: None,
        }
    }

    fn answer(structured: &Value, is_error: bool) -> CallToolResult {
        let Ok(result) = serde_json::from_value(json!({
            "content": [],
            "structuredContent": structured,
            "isError": is_error,
        })) else {
            panic!("valid tool result");
        };
        result
    }

    #[test]
    fn request_asks_list_events_ordered_by_start_time() {
        let req = request();
        assert_eq!(req.tool, "list_events");
        assert_eq!(req.arguments, json!({ "orderBy": "startTime" }));
    }

    #[test]
    fn picks_the_earliest_qualifying_event_within_seven_days() {
        let now = Timestamp::new(ms("2026-12-25T10:00:00Z"));
        let result = answer(
            &json!({
                "events": [
                    {
                        "summary": "Later",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-26T09:00:00+01:00" }
                    },
                    {
                        "summary": "Dentiste",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T14:30:00+01:00" }
                    },
                    {
                        "summary": "Too far",
                        "status": "confirmed",
                        "start": { "dateTime": "2027-01-05T10:00:00Z" }
                    }
                ]
            }),
            false,
        );
        assert_eq!(
            extract(&result, now),
            Ok(Some(line("2026-12-25T13:30:00Z", "Dentiste", now)))
        );
    }

    #[test]
    fn skips_all_day_started_cancelled_declined_and_untitled_events() {
        let now = Timestamp::new(ms("2026-12-25T10:00:00Z"));
        let result = answer(
            &json!({
                "events": [
                    {
                        "summary": "Jour férié",
                        "status": "confirmed",
                        "start": { "date": "2026-12-25" }
                    },
                    {
                        "summary": "En cours",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T09:30:00Z" }
                    },
                    {
                        "summary": "Pile maintenant",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T10:00:00Z" }
                    },
                    {
                        "summary": "Annulé",
                        "status": "cancelled",
                        "start": { "dateTime": "2026-12-25T11:00:00Z" }
                    },
                    {
                        "summary": "Refusé par moi",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T11:30:00Z" },
                        "attendees": [
                            { "self": true, "responseStatus": "declined" }
                        ]
                    },
                    {
                        "summary": "   ",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T12:00:00Z" }
                    },
                    {
                        "summary": "\u{200b}\u{2800}",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T12:15:00Z" }
                    },
                    {
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T12:30:00Z" }
                    },
                    {
                        "summary": "Refusé par un autre",
                        "status": "confirmed",
                        "start": { "dateTime": "2026-12-25T13:00:00Z" },
                        "attendees": [
                            { "self": false, "responseStatus": "declined" },
                            { "self": true, "responseStatus": "accepted" }
                        ]
                    }
                ]
            }),
            false,
        );
        assert_eq!(
            extract(&result, now),
            Ok(Some(line(
                "2026-12-25T13:00:00Z",
                "Refusé par un autre",
                now
            )))
        );
    }

    #[test]
    fn cleans_control_and_bidi_characters_from_titles() {
        let now = Timestamp::new(ms("2026-12-25T10:00:00Z"));
        let result = answer(
            &json!({
                "events": [{
                    "summary": "Point\u{202e}équipe\n2026",
                    "start": { "dateTime": "2026-12-25T11:00:00Z" }
                }]
            }),
            false,
        );
        assert_eq!(
            extract(&result, now),
            Ok(Some(line("2026-12-25T11:00:00Z", "Point équipe 2026", now)))
        );
    }

    #[test]
    fn returns_none_on_error_plain_text_empty_or_unreadable_response() {
        let now = Timestamp::new(ms("2026-12-25T10:00:00Z"));
        let errored = answer(
            &json!({
                "events": [{
                    "summary": "Dentiste",
                    "start": { "dateTime": "2026-12-25T11:00:00Z" }
                }]
            }),
            true,
        );
        assert_eq!(extract(&errored, now), Err("the server answered an error"));

        let text_only: CallToolResult = serde_json::from_value(json!({
            "content": [{ "type": "text", "text": "{\"events\":[]}" }]
        }))
        .expect("valid tool result");
        assert_eq!(
            extract(&text_only, now),
            Err("the answer has no structured content")
        );

        assert_eq!(extract(&answer(&json!({}), false), now), Ok(None));
        assert_eq!(
            extract(&answer(&json!({ "events": [] }), false), now),
            Ok(None)
        );
        assert_eq!(
            extract(&answer(&json!({ "events": "not-a-list" }), false), now),
            Err("the answer's events cannot be read")
        );
    }
}
