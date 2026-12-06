//! The session's commands (EF-15, EF-26, EF-27): closing the conversation
//! (`listen.stop`), and reading the history (`history.list`,
//! `history.get`). A pause (`listen.pause`) keeps the session as it is: the
//! next request continues it, so it needs nothing here.

use jarvis_protocol::{
    CommandError, CommandOutcome, HistoryCursor, PageSize, SessionId, StoreError,
};

use super::Orchestrator;

impl Orchestrator {
    /// Closes the conversation (`listen.stop`, EF-27): the running turn is
    /// interrupted, then a new session opens, which the next request starts.
    /// The closed session's turns are recorded as each ended; one with no
    /// turn leaves nothing in the history.
    pub async fn close_session(&self) {
        // Held while the session changes: no turn starts in between.
        let mut running = self.running.lock().await;
        match running.take() {
            Some(current) => self.stop(current).await,
            None => self.voice.stop().await,
        }
        let profile = self.profiles.active();
        self.shared.lock().close(&profile);
    }

    /// One page of the history (`history.list`, EF-15).
    pub(super) async fn history_list(
        &self,
        query: Option<String>,
        after: Option<HistoryCursor>,
        limit: u32,
    ) -> CommandOutcome {
        let Some(limit) = PageSize::new(limit) else {
            return CommandOutcome::Rejected {
                error: CommandError::InvalidArgument {
                    reason: format!(
                        "the page size must be 1 to {}",
                        jarvis_protocol::HISTORY_PAGE_MAX
                    ),
                },
            };
        };
        match self.sessions.list(query, after, limit).await {
            Ok(page) => CommandOutcome::Sessions {
                sessions: page.sessions,
                next: page.next,
            },
            Err(err) => unavailable(&err),
        }
    }

    /// One conversation (`history.get`, EF-15): the open one as it stands,
    /// its running turn included, or a recorded one.
    pub(super) async fn history_get(&self, session_id: SessionId) -> CommandOutcome {
        let open = {
            let shared = self.shared.lock();
            (shared.session.id() == &session_id).then(|| shared.session.to_session())
        };
        if let Some(session) = open {
            return CommandOutcome::Session { session };
        }
        match self.sessions.load(session_id.clone()).await {
            Ok(Some(session)) => CommandOutcome::Session { session },
            Ok(None) => CommandOutcome::Rejected {
                error: CommandError::UnknownSession { session_id },
            },
            Err(err) => unavailable(&err),
        }
    }
}

/// The history could not be read: logged, and refused without the reason.
fn unavailable(err: &StoreError) -> CommandOutcome {
    tracing::error!(error = %err, "cannot read the history");
    CommandOutcome::Rejected {
        error: CommandError::HistoryUnavailable,
    }
}
