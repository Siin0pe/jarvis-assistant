//! Events said aloud before they start: a spoken notice at the event's own
//! alarm, or the settings' lead for an event with none. The task starts in
//! `on_initialized`, the only point an MCP server gets its client's peer;
//! its notices go through a bounded queue and it waits when the queue is
//! full, so none is dropped.
//!
//! A whole-day event is not said. An event is said once per run of the
//! plugin: a restart within its lead says it again, the lesser harm for a
//! meeting.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    Localized, NoticeLevel, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PluginNotice,
    PluginNoticeMessage,
};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rmcp::model::{CustomNotification, ServerNotification};
use rmcp::service::RoleServer;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::agenda::Agenda;
use crate::event::{Event, MAX_TITLE_CHARS};
use crate::when;

/// How far ahead the calendars are read for alarms: a day and an hour,
/// past the longest lead the settings take.
const LOOKAHEAD: SignedDuration = SignedDuration::from_hours(25);

/// How often the calendars are read again: an event created on the
/// server, or on another device, is said within this delay; proposed. One
/// this plugin creates or imports is read at once.
const REFRESH: Duration = Duration::from_mins(5);

/// The longest sleep before the clock is read again. The sleep is on the
/// monotonic clock, which stops while the computer is suspended: without
/// this bound an alarm due during a suspend would wait the full delay.
const MAX_SLEEP: Duration = Duration::from_secs(60);

/// One occurrence that has been said: its series and its start.
type Said = (String, Timestamp);

/// The occurrences of `events` whose alarm has come and that have not
/// started yet nor been said, given the settings' `lead` for an event with
/// no alarm of its own.
pub(crate) fn due<'e>(
    events: &'e [Event],
    now: Timestamp,
    lead: Option<SignedDuration>,
    said: &HashSet<Said>,
) -> Vec<&'e Event> {
    events
        .iter()
        .filter(|event| !event.all_day && event.start > now)
        .filter(|event| {
            event
                .alarm
                .or(lead)
                .and_then(|lead| event.start.checked_sub(lead).ok())
                .is_some_and(|alarm| alarm <= now)
        })
        .filter(|event| !said.contains(&(event.uid.clone(), event.start)))
        .collect()
}

/// When the next alarm of `events` comes after `now`, if one does.
pub(crate) fn next_alarm(
    events: &[Event],
    now: Timestamp,
    lead: Option<SignedDuration>,
) -> Option<Timestamp> {
    events
        .iter()
        .filter(|event| !event.all_day)
        .filter_map(|event| event.start.checked_sub(event.alarm.or(lead)?).ok())
        .filter(|alarm| *alarm > now)
        .min()
}

/// Says each event aloud when its alarm comes, until `stop`.
pub(crate) async fn ring(
    agenda: Arc<Agenda>,
    notices: mpsc::Sender<PluginNoticeMessage>,
    stop: CancellationToken,
) {
    let lead = agenda.settings().reminder;
    let mut said: HashSet<Said> = HashSet::new();
    let mut events: Vec<Event> = Vec::new();
    let mut read_at: Option<tokio::time::Instant> = None;
    loop {
        let now = Timestamp::now();
        let zone = TimeZone::try_system().unwrap_or(TimeZone::UTC);
        if read_at.is_none_or(|at| at.elapsed() >= REFRESH) {
            let until = now.checked_add(LOOKAHEAD).unwrap_or(now);
            // A calendar that cannot be read says nothing here: the tools
            // report it when the user asks.
            events = agenda.planning(now, until, &zone).await.events;
            read_at = Some(tokio::time::Instant::now());
        }
        said.retain(|(_, start)| *start > now);
        let ringing: Vec<Event> = due(&events, now, lead, &said)
            .into_iter()
            .cloned()
            .collect();
        for event in ringing {
            let message = PluginNoticeMessage::Show(notice(&event, now, &zone));
            if notices.send(message).await.is_err() {
                // The client is gone, and its process stops the server.
                return;
            }
            said.insert((event.uid.clone(), event.start));
        }
        let wait = next_alarm(&events, now, lead)
            .map_or(MAX_SLEEP, |next| {
                let ms = next.duration_since(now).as_millis().max(1);
                Duration::from_millis(u64::try_from(ms).unwrap_or(u64::MAX))
            })
            .min(MAX_SLEEP);
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(wait) => {}
            () = agenda.changed().notified() => read_at = None,
        }
    }
}

/// The spoken notice of `event`, in each language: when it starts and its
/// title.
pub(crate) fn notice(event: &Event, now: Timestamp, zone: &TimeZone) -> PluginNotice {
    let minutes = event.start.duration_since(now).as_mins().max(1);
    let at = when::shown(event.start, zone);
    let hour = at.rsplit(' ').next().unwrap_or(&at).to_owned();
    let title: String = event.title.trim().chars().take(MAX_TITLE_CHARS).collect();
    let (en_title, fr_title) = if title.is_empty() {
        ("an event".to_owned(), "un événement".to_owned())
    } else {
        (title.clone(), title)
    };
    let end = |title: &str| if title.ends_with('.') { "" } else { "." };
    PluginNotice {
        level: NoticeLevel::Info,
        text: Localized {
            en: format!("In {minutes} min, at {hour}: {en_title}{}", end(&en_title)),
            fr: format!(
                "Dans {minutes} min, à {hour} : {fr_title}{}",
                end(&fr_title)
            ),
        },
        spoken: true,
        actions: Vec::new(),
        tag: Some(format!("agenda-{}-{}", event.uid, event.start.as_second())),
    }
}

/// Sends the plugin's notices to the client.
pub(crate) async fn forward(
    mut notices: mpsc::Receiver<PluginNoticeMessage>,
    peer: rmcp::Peer<RoleServer>,
    stop: CancellationToken,
) {
    loop {
        let message = tokio::select! {
            () = stop.cancelled() => return,
            message = notices.recv() => match message {
                Some(message) => message,
                None => return,
            },
        };
        let (method, params) = match &message {
            PluginNoticeMessage::Show(notice) => {
                (PLUGIN_NOTICE_METHOD, serde_json::to_value(notice))
            }
            PluginNoticeMessage::Clear(clear) => {
                (PLUGIN_NOTICE_CLEAR_METHOD, serde_json::to_value(clear))
            }
        };
        // These types always serialize; one that cannot is dropped rather
        // than keep the task waiting.
        let Ok(params) = params else { continue };
        let notification = CustomNotification::new(method, Some(params));
        if peer
            .send_notification(ServerNotification::CustomNotification(notification))
            .await
            .is_err()
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
