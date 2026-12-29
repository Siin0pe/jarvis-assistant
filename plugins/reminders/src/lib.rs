//! `jarvis.reminders`: the reminders plugin's MCP server, with the
//! tools that create, list, change and answer reminders and the task that
//! rings them.
//!
//! A reminder keeps a local date and time with its IANA time zone, so the
//! same hour comes back across a daylight-saving change; a repeat is daily,
//! every weekday, chosen weekdays, a day of the month (the last day when the
//! month is shorter) or a year. The missed ones ring together when the
//! server starts, each as a spoken notice with « C'est fait » and « Plus
//! tard » and a tag of its own; the plugin closes it with
//! `notifications/jarvis/notice_clear` once the user answers.
//!
//! The data is the plugin's own: `reminders.json` under
//! `<data folder>/plugin-data/jarvis.reminders/`, written on a temporary file,
//! synced and renamed into place, so a crash never leaves half a file. The
//! HUD's list widget is a follow-up: this build has no widget.
//!
//! ```
//! assert_eq!(jarvis_reminders::MAX_TEXT_CHARS, 250);
//! ```

#![forbid(unsafe_code)]
mod error;
mod given;
mod heard;
mod model;
mod names;
mod period;
mod ring;
mod said;
mod said_length;
mod server;
mod spoken;
mod store;
mod wanted;
mod words;

pub use error::RemindersError;
pub use model::MAX_TEXT_CHARS;
pub use said::MissingWhen;
pub use server::RemindersServer;
