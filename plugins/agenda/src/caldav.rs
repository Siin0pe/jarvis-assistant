//! The `CalDAV` calendar of the settings (RFC 4791), over HTTPS: its events
//! over a window with a `calendar-query` `REPORT` (7.8), and a new event
//! with a `PUT` that never replaces a resource (5.3.2, `If-None-Match: *`).
//! A server that schedules (RFC 6638) sends the invitations of an event
//! with attendees itself.
//!
//! The password goes in the `Authorization` header of each request, which
//! follows no redirection: a calendar that moved is reported, never
//! followed with the password to another place.

use std::time::Duration;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use reqwest::header::{CONTENT_TYPE, IF_NONE_MATCH};
use reqwest::{Method, StatusCode};

use crate::error::AgendaError;
use crate::settings::CalDavAccount;

mod multistatus;

/// How long one request may take, connection included: a calendar server
/// on a home connection answers in seconds; proposed.
const TIMEOUT: Duration = Duration::from_secs(30);

/// The largest answer read, 16 MiB: a year of a busy calendar is a few
/// megabytes of iCalendar; proposed.
const MAX_ANSWER_BYTES: usize = 16 * 1024 * 1024;

/// The client of one `CalDAV` calendar.
#[derive(Debug, Clone)]
pub(crate) struct CalDav {
    client: reqwest::Client,
    account: CalDavAccount,
}

impl CalDav {
    /// The client of `account`.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Server`] when the HTTP client cannot be built (its
    /// TLS backend fails to start).
    pub(crate) fn new(account: CalDavAccount) -> Result<Self, AgendaError> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("Jarvis-agenda/", env!("CARGO_PKG_VERSION")))
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| {
                AgendaError::Server(format!("cannot be reached: {}", plain(&error)))
            })?;
        Ok(Self { client, account })
    }

    /// The calendars (`VCALENDAR` texts) of the events that overlap
    /// `[from, until)`.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Server`] when the server cannot be reached, refuses
    /// the request or gives an answer that is not a `multistatus`.
    pub(crate) async fn calendars(
        &self,
        from: Timestamp,
        until: Timestamp,
    ) -> Result<Vec<String>, AgendaError> {
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop><C:calendar-data/></D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT">
        <C:time-range start="{}" end="{}"/>
      </C:comp-filter>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>"#,
            utc(from),
            utc(until)
        );
        let report = Method::from_bytes(b"REPORT")
            .map_err(|_never| AgendaError::Server("refused the request".to_owned()))?;
        let response = self
            .client
            .request(report, self.account.url.clone())
            .basic_auth(&self.account.username, Some(self.account.password.reveal()))
            .header("Depth", "1")
            .header(CONTENT_TYPE, "application/xml; charset=utf-8")
            .body(body)
            .send()
            .await
            .map_err(|error| unreachable(&error))?;
        let status = response.status();
        if status != StatusCode::MULTI_STATUS {
            return Err(refused(status));
        }
        let bytes = read_limited(response).await?;
        let text = String::from_utf8(bytes).map_err(|_not_utf8| {
            AgendaError::Server("answered with text that is not UTF-8".to_owned())
        })?;
        multistatus::calendars(&text).map_err(|why| {
            AgendaError::Server(format!("gave an answer that cannot be read: {}", why.0))
        })
    }

    /// Creates the event `calendar` as the resource `<uid>.ics` of the
    /// calendar; refused by the server when one of that name exists.
    ///
    /// # Errors
    ///
    /// [`AgendaError::Server`] when the server cannot be reached or refuses.
    pub(crate) async fn create(&self, uid: &str, calendar: String) -> Result<(), AgendaError> {
        let url = self
            .account
            .url
            .join(&format!("{}.ics", resource_name(uid)))
            .map_err(|_bad| AgendaError::Server("refused the event's address".to_owned()))?;
        let response = self
            .client
            .put(url)
            .basic_auth(&self.account.username, Some(self.account.password.reveal()))
            .header(IF_NONE_MATCH, "*")
            .header(CONTENT_TYPE, "text/calendar; charset=utf-8")
            .body(calendar)
            .send()
            .await
            .map_err(|error| unreachable(&error))?;
        match response.status() {
            StatusCode::CREATED | StatusCode::NO_CONTENT | StatusCode::OK => Ok(()),
            status => Err(refused(status)),
        }
    }
}

/// `uid` as a resource name: letters, digits, `-` and `_` kept, anything
/// else as `-`, so the name never leaves the calendar's folder.
fn resource_name(uid: &str) -> String {
    uid.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// `at` as a `CalDAV` time range bound, `20261210T090000Z`.
fn utc(at: Timestamp) -> String {
    at.to_zoned_datetime(TimeZone::UTC)
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string()
}

/// Reads at most [`MAX_ANSWER_BYTES`] of the answer, chunk by chunk.
async fn read_limited(mut response: reqwest::Response) -> Result<Vec<u8>, AgendaError> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| unreachable(&error))?
    {
        if body.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Err(AgendaError::Server(format!(
                "answered with more than {MAX_ANSWER_BYTES} bytes: ask for a shorter period"
            )));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// The error of a status the plugin did not ask for.
fn refused(status: StatusCode) -> AgendaError {
    AgendaError::Server(match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            "refused the user name or the password: the user checks them in Réglages, « Fonctions », Agenda".to_owned()
        }
        StatusCode::PRECONDITION_FAILED => "already holds an event of this name".to_owned(),
        status if status.is_redirection() => {
            "says the calendar moved: the user checks its address in Réglages, « Fonctions », Agenda".to_owned()
        }
        status => format!("answered {status}"),
    })
}

/// The error of a request that got no answer, without the URL `reqwest`
/// puts in it.
fn unreachable(error: &reqwest::Error) -> AgendaError {
    AgendaError::Server(format!("cannot be reached: {}", plain(error)))
}

/// `error` without its URL.
fn plain(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        "no answer in time"
    } else if error.is_connect() {
        "the connection failed"
    } else if error.is_body() || error.is_decode() {
        "the answer broke off"
    } else {
        "the request failed"
    };
    kind.to_owned()
}

#[cfg(test)]
mod tests {
    use super::resource_name;

    #[test]
    fn a_resource_name_never_leaves_the_calendar() {
        assert_eq!(resource_name("abc-1_2"), "abc-1_2");
        assert_eq!(resource_name("../../x@y"), "------x-y");
    }
}
