//! The reminders themselves: the file they live in, the clock, and the task
//! that rings them with no call at all.
//!
//! The task starts in `on_initialized`, the only point an MCP server gets its
//! client's peer. Its notices go through a bounded queue and it waits when
//! the queue is full, so none is dropped.
//!
//! At each turn it also sends the reminder that rings next, or that none
//! will (JAR-543): the core drops a notice past its own queue, so what comes
//! next is sent again at most [`MAX_SLEEP`] later.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    Localized, NoticeLevel, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD,
    PLUGIN_UPCOMING_METHOD, PluginNotice, PluginNoticeAction, PluginNoticeClear,
    PluginNoticeMessage, PluginUpcoming,
};
use rmcp::model::{CustomNotification, ServerNotification};
use rmcp::service::RoleServer;
use serde_json::json;
use tokio::sync::{Mutex, mpsc};
use tokio_util::sync::CancellationToken;

use crate::error::RemindersError;
use crate::names::{DONE, SNOOZE};
use crate::store::file::FILE_NAME;
use crate::store::{Due, Store};

/// The minutes « Plus tard » waits, from the design's example (« dans dix
/// minutes »); proposed.
pub(crate) const SNOOZE_MINUTES: u32 = 10;

/// The longest the scheduler sleeps before it reads the clock again. The
/// sleep is on the monotonic clock, which stops while the computer is
/// suspended and ignores a change of the system's time: without this bound a
/// reminder due during a suspend would ring when the full wait had passed.
const MAX_SLEEP: Duration = Duration::from_secs(60);

/// The clock the scheduler reads.
pub(crate) trait Clock: Send + Sync {
    /// Now, in milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// The system's clock.
#[derive(Debug, Clone, Copy, Default)]
struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        let ms = jiff::Timestamp::now().as_millisecond().max(0);
        // A clock set before 1970 cannot ring a reminder in any useful way;
        // it reads as the epoch.
        let Ok(ms) = u64::try_from(ms) else {
            return 0;
        };
        ms
    }
}

/// The reminders and the file they live in.
pub(crate) struct Reminders {
    folder: PathBuf,
    /// The reminders, changed one call at a time.
    pub(crate) state: Mutex<Store>,
    /// Serializes the saves: each writes the latest state.
    saving: Mutex<()>,
    /// The clock the scheduler and a snooze read.
    pub(crate) clock: Arc<dyn Clock>,
    /// Wakes the scheduler when a tool changed what comes due.
    wake: tokio::sync::Notify,
    /// Where a notice goes once the client is initialized.
    pub(crate) notices: parking_lot::Mutex<Option<mpsc::Sender<PluginNoticeMessage>>>,
}

impl std::fmt::Debug for Reminders {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reminders")
            .field("folder", &self.folder.join(FILE_NAME))
            .finish_non_exhaustive()
    }
}

impl Reminders {
    /// The reminders of `folder`, read at once so a file this build cannot
    /// use refuses the start.
    pub(crate) fn open(folder: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, RemindersError> {
        let state = Store::load(&folder)?;
        Ok(Self {
            folder,
            state: Mutex::new(state),
            saving: Mutex::new(()),
            clock,
            wake: tokio::sync::Notify::new(),
            notices: parking_lot::Mutex::new(None),
        })
    }

    /// Writes the latest state, on the blocking pool and outside the
    /// state's lock. The write runs in a task of its own, so a cancelled
    /// call still finishes it and no later save overtakes an earlier one.
    pub(crate) async fn save(self: &Arc<Self>) -> Result<(), RemindersError> {
        let this = Arc::clone(self);
        tokio::spawn(async move { this.save_now().await })
            .await
            .map_err(|error| RemindersError::Save {
                path: self.folder.join(FILE_NAME),
                source: std::io::Error::other(error),
            })?
    }

    /// The body of [`save`](Self::save): one write at a time, of the latest
    /// state.
    async fn save_now(&self) -> Result<(), RemindersError> {
        let _saving = self.saving.lock().await;
        let snapshot = self.state.lock().await.clone();
        let folder = self.folder.clone();
        tokio::task::spawn_blocking(move || snapshot.save(&folder))
            .await
            .map_err(|error| RemindersError::Save {
                path: self.folder.join(FILE_NAME),
                source: std::io::Error::other(error),
            })?
    }

    /// Wakes the scheduler: what comes due may have changed.
    pub(crate) fn reschedule(&self) {
        self.wake.notify_one();
    }

    /// Closes a reminder's notice, once its button or a spoken answer was
    /// taken.
    pub(crate) async fn clear(&self, tag: String) {
        let sender = self.notices.lock().clone();
        if let Some(sender) = sender
            && sender
                .send(PluginNoticeMessage::Clear(PluginNoticeClear { tag }))
                .await
                .is_err()
        {
            // Nobody reads any more: the client is gone, and its process
            // stops the whole server.
        }
    }
}

/// The reminders of `folder`, with the system's clock.
///
/// # Errors
///
/// When the reminders file cannot be read or is not one this build can use.
pub(crate) fn open(folder: PathBuf) -> Result<Reminders, RemindersError> {
    Reminders::open(folder, Arc::new(SystemClock))
}

/// Rings every reminder that comes due, as the design asks: the missed ones
/// together at the start, then each at its own time.
pub(crate) async fn schedule(
    reminders: Arc<Reminders>,
    notices: mpsc::Sender<PluginNoticeMessage>,
    stop: CancellationToken,
) {
    loop {
        let now = reminders.clock.now_ms();
        let due = {
            let state = reminders.state.lock().await;
            state.due(now)
        };
        let due = match due {
            Ok(due) => due,
            // A stored reminder that cannot be read was refused at the
            // start; nothing useful is left to do here.
            Err(_broken) => return,
        };
        // At least once: a reminder is shown, then marked rung, so neither a
        // failed save nor a client gone halfway loses one. A crash between
        // the notice and the save rings it again at the next start, the
        // lesser harm for a reminder.
        let mut rung = Vec::new();
        let mut client_gone = false;
        for reminder in due {
            let notice = notice(&reminder);
            if notices
                .send(PluginNoticeMessage::Show(notice))
                .await
                .is_err()
            {
                // The client is gone: the reminders not shown stay due.
                client_gone = true;
                break;
            }
            rung.push(reminder);
        }
        if !rung.is_empty() {
            {
                let mut state = reminders.state.lock().await;
                for reminder in &rung {
                    if state.mark_rung(reminder, now).is_err() {
                        return;
                    }
                }
            }
            // A failed save keeps the state in memory, and the next save
            // writes it: no reminder rings twice in this run, and none is
            // lost.
            if reminders.save().await.is_err() {
                continue;
            }
        }
        if client_gone {
            return;
        }
        let next = {
            let state = reminders.state.lock().await;
            state.next_up()
        };
        let next = match next {
            Ok(next) => next,
            Err(_broken) => return,
        };
        let wait = next.as_ref().map_or(MAX_SLEEP, |next| {
            Duration::from_millis(next.at_ms.get().saturating_sub(now).max(1)).min(MAX_SLEEP)
        });
        let upcoming = PluginNoticeMessage::Upcoming(PluginUpcoming { next });
        if notices.send(upcoming).await.is_err() {
            return;
        }
        tokio::select! {
            () = stop.cancelled() => return,
            () = reminders.wake.notified() => {}
            () = tokio::time::sleep(wait) => {}
        }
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
        let Some(notification) = notification(&message) else {
            continue;
        };
        if peer
            .send_notification(ServerNotification::CustomNotification(notification))
            .await
            .is_err()
        {
            return;
        }
    }
}

/// The MCP notification of one of the plugin's messages.
fn notification(message: &PluginNoticeMessage) -> Option<CustomNotification> {
    let (method, params) = match message {
        PluginNoticeMessage::Show(notice) => (PLUGIN_NOTICE_METHOD, serde_json::to_value(notice)),
        PluginNoticeMessage::Clear(clear) => {
            (PLUGIN_NOTICE_CLEAR_METHOD, serde_json::to_value(clear))
        }
        PluginNoticeMessage::Upcoming(upcoming) => {
            (PLUGIN_UPCOMING_METHOD, serde_json::to_value(upcoming))
        }
    };
    match params {
        Ok(params) => Some(CustomNotification::new(method, Some(params))),
        // These types always serialize; a value that cannot is dropped
        // rather than keep the scheduler waiting.
        Err(_unserializable) => None,
    }
}

/// The notice that rings `due`, in each language, with a button to mark it
/// done and one to postpone it.
fn notice(due: &Due) -> PluginNotice {
    let end = if due.text.ends_with('.') { "" } else { "." };
    let both = |en: String, fr: String| Localized { en, fr };
    let action = |en: &str, fr: &str, tool: &str, arguments| PluginNoticeAction {
        label: both(en.to_owned(), fr.to_owned()),
        tool: tool.to_owned(),
        arguments,
    };
    PluginNotice {
        level: NoticeLevel::Info,
        text: both(
            format!("Reminder: {}{end}", due.text),
            format!("Rappel : {}{end}", due.text),
        ),
        spoken: true,
        actions: vec![
            action("Done", "C'est fait", DONE, json!({ "id": &due.id })),
            action(
                "Later",
                "Plus tard",
                SNOOZE,
                json!({ "id": &due.id, "minutes": SNOOZE_MINUTES }),
            ),
        ],
        tag: Some(tag(&due.id)),
    }
}

/// A reminder's notice tag, so a later one replaces it and
/// `notice_clear` closes it.
pub(crate) fn tag(id: &str) -> String {
    format!("reminder-{id}")
}

#[cfg(test)]
mod tests;
