//! The agenda as the tools see it: the local agenda and the `CalDAV`
//! calendar of the settings read together, an event created in one of
//! them, a calendar file imported into the local one.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use tokio::sync::Notify;

use crate::caldav::CalDav;
use crate::error::AgendaError;
use crate::event::{CalendarName, Event, NewEvent};
use crate::ics::{self, Source};
use crate::local::{self, LocalAgenda};
use crate::settings::{CalDavSetting, Settings};

/// The occurrences read over a window, and what could not be read.
#[derive(Debug, Default)]
pub(crate) struct Planning {
    /// The occurrences, in order.
    pub(crate) events: Vec<Event>,
    /// Why a calendar or a file is left out, for the model to tell.
    pub(crate) problems: Vec<String>,
}

/// The `CalDAV` calendar, as the settings left it.
#[derive(Debug, Clone)]
enum Remote {
    None,
    Ready(CalDav),
    Broken(String),
}

/// The plugin's calendars.
#[derive(Debug, Clone)]
pub(crate) struct Agenda {
    local: LocalAgenda,
    remote: Remote,
    settings: Settings,
    changed: Arc<Notify>,
}

impl Agenda {
    /// The calendars of the plugin's folder `data` and of `settings`.
    pub(crate) fn new(data: &Path, settings: Settings) -> Self {
        let remote = match &settings.caldav {
            CalDavSetting::None => Remote::None,
            CalDavSetting::Ready(account) => match CalDav::new(account.clone()) {
                Ok(client) => Remote::Ready(client),
                Err(error) => Remote::Broken(error.to_string()),
            },
            CalDavSetting::Broken { key, reason } => Remote::Broken(
                AgendaError::Setting {
                    key,
                    reason: reason.clone(),
                }
                .to_string(),
            ),
        };
        Self {
            local: LocalAgenda::new(data),
            remote,
            settings,
            changed: Arc::new(Notify::new()),
        }
    }

    /// The settings the plugin started with.
    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Signalled when this plugin adds an event, so the alarms are read
    /// again at once; a signal sent while nobody waits is kept for the next
    /// wait.
    pub(crate) fn changed(&self) -> &Notify {
        &self.changed
    }

    /// Whether a `CalDAV` calendar is set and usable.
    pub(crate) fn has_caldav(&self) -> bool {
        matches!(self.remote, Remote::Ready(_))
    }

    /// The occurrences of every calendar over `[from, until)`; a calendar
    /// that cannot be read is told in `problems`, the others still read.
    pub(crate) async fn planning(
        &self,
        from: Timestamp,
        until: Timestamp,
        zone: &TimeZone,
    ) -> Planning {
        let mut planning = Planning::default();
        let local = self.local.clone();
        let read = tokio::task::spawn_blocking(move || local.files()).await;
        match read {
            Ok(Ok(files)) => {
                for file in files {
                    let source = Source {
                        text: &file.text,
                        name: &file.name,
                        calendar: CalendarName::Local,
                    };
                    match ics::occurrences(&source, from, until, zone) {
                        Ok(events) => planning.events.extend(events),
                        Err(error) => planning.problems.push(error.to_string()),
                    }
                }
            }
            Ok(Err(error)) => planning.problems.push(error.to_string()),
            Err(error) => planning.problems.push(error.to_string()),
        }
        match &self.remote {
            Remote::None => {}
            Remote::Broken(reason) => planning.problems.push(format!("CalDAV: {reason}")),
            Remote::Ready(client) => match client.calendars(from, until).await {
                Ok(calendars) => {
                    for text in &calendars {
                        let source = Source {
                            text,
                            name: "the CalDAV calendar",
                            calendar: CalendarName::CalDav,
                        };
                        match ics::occurrences(&source, from, until, zone) {
                            Ok(events) => planning.events.extend(events),
                            Err(error) => planning.problems.push(error.to_string()),
                        }
                    }
                }
                Err(error) => planning.problems.push(error.to_string()),
            },
        }
        planning
            .events
            .sort_by_key(|event| (event.start, event.end));
        planning
    }

    /// Creates `new` in `calendar`: the `CalDAV` one when the call names none
    /// and one is set, else the local one. An event that invites people
    /// goes to the `CalDAV` calendar, whose server sends the invitations.
    ///
    /// # Errors
    ///
    /// [`AgendaError::NoCalDav`] when the `CalDAV` calendar is asked for and
    /// none is set, [`AgendaError::NoInvitations`] for people invited
    /// without one or without the user's address, and the errors of the
    /// file or the server.
    pub(crate) async fn create(
        &self,
        new: &NewEvent,
        calendar: Option<CalendarName>,
        now: Timestamp,
    ) -> Result<CalendarName, AgendaError> {
        let inviting = !new.attendees().is_empty();
        let calendar = match calendar {
            Some(calendar) => calendar,
            None if self.has_caldav() || inviting => CalendarName::CalDav,
            None => CalendarName::Local,
        };
        if inviting && calendar == CalendarName::Local {
            return Err(AgendaError::NoInvitations(
                "the local agenda sends no invitation: an event with people goes to the CalDAV calendar",
            ));
        }
        if calendar == CalendarName::CalDav {
            match &self.remote {
                Remote::Ready(_) => {}
                Remote::None => return Err(AgendaError::NoCalDav),
                Remote::Broken(reason) => return Err(AgendaError::Server(reason.clone())),
            }
        }
        let uid = format!("{}@jarvis", uuid::Uuid::now_v7());
        let text = ics::calendar_of(new, &uid, self.settings.organizer.as_ref(), now)?;
        match calendar {
            CalendarName::Local => {
                let local = self.local.clone();
                let name = format!("{uid}.ics").replace('@', "-");
                tokio::task::spawn_blocking(move || local.add(&name, &text))
                    .await
                    .map_err(|error| AgendaError::Io {
                        path: PathBuf::new(),
                        source: std::io::Error::other(error),
                    })??;
            }
            CalendarName::CalDav => match &self.remote {
                Remote::Ready(client) => client.create(&uid, text).await?,
                Remote::None => return Err(AgendaError::NoCalDav),
                Remote::Broken(reason) => return Err(AgendaError::Server(reason.clone())),
            },
        }
        self.changed.notify_one();
        Ok(calendar)
    }

    /// Imports the calendar file `path` into the local agenda as a copy;
    /// gives how many events it holds. The file itself is left as it is.
    ///
    /// # Errors
    ///
    /// The errors of the file, [`AgendaError::Unreadable`] when it is not
    /// iCalendar, and [`AgendaError::Invalid`] when it holds no event.
    pub(crate) async fn import(&self, path: PathBuf) -> Result<usize, AgendaError> {
        let local = self.local.clone();
        let count = tokio::task::spawn_blocking(move || {
            let file = local::read_calendar(&path)?;
            let source = Source {
                text: &file.text,
                name: &file.name,
                calendar: CalendarName::Local,
            };
            let count = ics::count_events(&source)?;
            if count == 0 {
                return Err(AgendaError::Invalid(format!(
                    "{} holds no event",
                    file.name
                )));
            }
            let name = format!("import-{}.ics", uuid::Uuid::now_v7());
            local.add(&name, &file.text)?;
            Ok(count)
        })
        .await
        .map_err(|error| AgendaError::Io {
            path: PathBuf::new(),
            source: std::io::Error::other(error),
        })??;
        self.changed.notify_one();
        Ok(count)
    }
}
