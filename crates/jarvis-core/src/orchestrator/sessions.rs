//! The session's commands (EF-15, EF-26, EF-27): ending the conversation
//! (`listen.stop`, « au revoir »), reading the history (`history.list`,
//! `history.get`), continuing a past conversation (`history.resume`) and
//! deleting one (`history.delete`). A pause (`listen.pause`, the short
//! intent request's `pause`) and
//! the return to rest keep the session as it is: the wake that resumes it
//! continues it, so they need nothing here. The conversation's end without
//! an exchange closes it.

use std::sync::Arc;

use jarvis_protocol::{
    CommandError, CommandOutcome, Event, HistoryCursor, PageSize, SessionId, StoreError,
};

use super::Orchestrator;
use crate::sessions::OpenSession;

impl Orchestrator {
    /// Ends the conversation (EF-27): listening stops first, so nothing more
    /// is heard as a request, then the session is closed.
    pub(super) async fn end_conversation(&self) {
        self.listen.stop().await;
        self.close_session().await;
    }

    /// The conversation's end came without an exchange
    /// ([`ListenTimeouts::session_end`](crate::ListenTimeouts::session_end)):
    /// listening was stopped, and the session closes as `listen.stop`
    /// closes it, unless a wake, an exchange or a turn came meanwhile.
    pub(super) async fn end_session_at_rest(&self) {
        if self.listen.take_session_due() {
            self.close_session().await;
        }
    }

    /// Closes the conversation (`listen.stop`, EF-27): the running turn is
    /// interrupted, then a new session opens, which the next request starts.
    /// The closed session's turns are recorded as each ended; one with no
    /// turn leaves nothing in the history. The memory then keeps its
    /// requests in the background, once the history wrote them (EF-29,
    /// ADR-0039): the close never waits for the disk.
    pub async fn close_session(&self) {
        let closed = {
            // Held while the session changes: no turn starts in between, and
            // any draining turn task finishes before the session is replaced
            // or Jarvis shuts down (ADR-0165).
            let _running = self.interrupt_held().await;
            self.wait_draining().await;
            let profile = self.profiles.active();
            self.settle_pending_switch();
            let mut shared = self.shared.lock();
            let closed = shared.take(&profile);
            self.bus.publish(
                None,
                Event::SessionChanged {
                    exchanges: Vec::new(),
                },
            );
            closed
        };
        self.remember(&closed);
    }

    /// Continues a past conversation (`history.resume`, EF-15). It is read
    /// first, so an unknown one or a failed read leaves the conversation in
    /// progress untouched; then the running turn ends, the open session
    /// closes as `listen.stop` closes it, and the recorded one opens: the
    /// next request's turn reads its turns as history, shared, not copied.
    /// The open session asked again is left as it is.
    pub(super) async fn history_resume(&self, session_id: SessionId) -> CommandOutcome {
        // A delete of the same session waits: it cannot happen between the
        // read and the switch.
        let _change = self.history_change.lock().await;
        if self.shared.lock().session.id() == &session_id {
            return CommandOutcome::Accepted;
        }
        let session = match self.sessions.load(session_id.clone()).await {
            Ok(Some(session)) => session,
            Ok(None) => {
                return CommandOutcome::Rejected {
                    error: CommandError::UnknownSession { session_id },
                };
            }
            Err(err) => return unavailable(&err),
        };
        // Held while the session changes, as `close_session` holds it.
        let closed = match self.interrupt_for_change().await {
            Ok(_running) => {
                self.settle_pending_switch();
                let mut shared = self.shared.lock();
                let closed = shared.resume(session);
                let exchanges = shared.session.recent_exchanges();
                self.bus.publish(None, Event::SessionChanged { exchanges });
                closed
            }
            Err(error) => return CommandOutcome::Rejected { error },
        };
        self.remember(&closed);
        CommandOutcome::Accepted
    }

    /// Deletes a conversation and its turns (`history.delete`, EF-15).
    ///
    /// The open one, once it has a turn, is deleted with the running lock
    /// held, so no turn starts meanwhile: its running turn is interrupted
    /// (a conversation cannot go on once deleted), it is closed, then
    /// deleted, and opened again as it was when the store fails, its turns
    /// kept for a retry. Whether the store fails is known only by trying,
    /// so that failure is the one case where the turn was cut for nothing.
    /// An empty open one was never recorded and is unknown, as any session
    /// never recorded.
    pub(super) async fn history_delete(&self, session_id: SessionId) -> CommandOutcome {
        let _change = self.history_change.lock().await;
        // Refused while an update installs, the open session or another.
        if self.running.lock().await.installing() {
            return CommandOutcome::Rejected {
                error: CommandError::UpdateInstalling,
            };
        }
        let open = {
            let shared = self.shared.lock();
            shared.session.id() == &session_id && !shared.session.is_empty()
        };
        if !open {
            return deleted(self.sessions.delete(session_id.clone()).await, session_id);
        }
        let _running = match self.interrupt_for_change().await {
            Ok(running) => running,
            Err(error) => return CommandOutcome::Rejected { error },
        };
        let profile = self.profiles.active();
        self.settle_pending_switch();
        let closed = {
            let mut shared = self.shared.lock();
            let closed = shared.take(&profile);
            self.bus.publish(
                None,
                Event::SessionChanged {
                    exchanges: Vec::new(),
                },
            );
            closed
        };
        match self.sessions.delete(session_id.clone()).await {
            // Its turns may all have been waiting to be written: deleted
            // before they were, it is no less gone.
            Ok(_) => CommandOutcome::Accepted,
            Err(err) => {
                // The new empty session gives nothing to the memory.
                let mut shared = self.shared.lock();
                drop(shared.reopen(closed));
                let exchanges = shared.session.recent_exchanges();
                self.bus.publish(None, Event::SessionChanged { exchanges });
                unavailable(&err)
            }
        }
    }

    /// Hands a closed session's requests since it was opened to the memory
    /// (ADR-0039), once the manager has written its turns. A deleted session
    /// gives none.
    fn remember(&self, closed: &OpenSession) {
        let sessions = Arc::clone(&self.sessions);
        self.memory.keep_after(
            async move { sessions.flush().await },
            closed.id(),
            &closed.context_since_opened(),
        );
    }

    /// One page of the history (`history.list`, EF-15).
    pub(super) async fn history_list(
        &self,
        query: Option<String>,
        after: Option<HistoryCursor>,
        limit: PageSize,
    ) -> CommandOutcome {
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
        let open = self.shared.lock().session.snapshot();
        if open.id() == &session_id {
            // The turns are copied after the lock, not under it.
            return CommandOutcome::Session {
                session: open.into_session(),
            };
        }
        // The manager writes what waits first: a session closed a moment
        // ago is read whole.
        match self.sessions.load(session_id.clone()).await {
            Ok(Some(session)) => CommandOutcome::Session { session },
            Ok(None) => CommandOutcome::Rejected {
                error: CommandError::UnknownSession { session_id },
            },
            Err(err) => unavailable(&err),
        }
    }
}

/// The answer to the delete of a session that is not open.
fn deleted(result: Result<bool, StoreError>, session_id: SessionId) -> CommandOutcome {
    match result {
        Ok(true) => CommandOutcome::Accepted,
        Ok(false) => CommandOutcome::Rejected {
            error: CommandError::UnknownSession { session_id },
        },
        Err(err) => unavailable(&err),
    }
}

/// The history could not be read or changed: logged, and refused without
/// the reason.
fn unavailable(err: &StoreError) -> CommandOutcome {
    tracing::error!(error = %err, "cannot read or change the history");
    CommandOutcome::Rejected {
        error: CommandError::HistoryUnavailable,
    }
}
