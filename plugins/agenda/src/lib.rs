//! `jarvis.agenda`: the agenda plugin's MCP server, with the tools that
//! read the planning, create an event, find free periods and import a
//! calendar file, and the task that says each event aloud before it
//! starts.
//!
//! Two calendars are read together: the local agenda, one `.ics` file per
//! event or imported calendar under `<data folder>/plugin-data/jarvis.agenda/
//! calendar/`, written once and never changed or deleted; and the `CalDAV`
//! calendar of the settings (RFC 4791), over HTTPS. A repeating event is
//! expanded on each occurrence and a time is placed on its zone, with the
//! IANA database `ical-rs` takes from `jiff`.
//!
//! An event with attendees goes to the `CalDAV` calendar, whose server sends
//! the invitations (RFC 6638): the manifest makes the permission gate ask
//! the user first (`confirm = "invite"` when `/attendees` is not empty).
//! The plugin deletes nothing. Outlook's own calendar through COM is not
//! read: an Outlook user reaches it through its `CalDAV` or `.ics` export.
//!
//! ```
//! assert_eq!(jarvis_agenda::MAX_TITLE_CHARS, 250);
//! ```

#![forbid(unsafe_code)]
mod agenda;
mod caldav;
mod error;
mod event;
mod ics;
mod local;
mod names;
mod ring;
mod server;
mod settings;
mod slots;
mod when;

pub use error::AgendaError;
pub use event::MAX_TITLE_CHARS;
pub use server::AgendaServer;
