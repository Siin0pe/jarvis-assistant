//! Sessions (EF-15, EF-26, EF-27): the conversation in progress
//! ([`OpenSession`]) and the [`SessionManager`], which records each turn
//! through the [`SessionStore`] port and reads the history back.
//!
//! The core holds no SQL: `jarvis-storage` implements the port, the
//! application wires it (ADR-0012, ADR-0036).

use std::collections::VecDeque;
use std::sync::Arc;

use jarvis_protocol::{
    HistoryCursor, HistoryPage, HistoryQuery, ModelProfileId, PageSize, Session, SessionHead,
    SessionId, SessionStore, StoreError, Turn, TurnId,
};
use parking_lot::Mutex;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use uuid::Uuid;

/// The conversation in progress: its turns are shared with the engine, which
/// reads them as history ([`TurnContext::history`](jarvis_protocol::TurnContext::history))
/// without copying their text.
#[derive(Debug, Clone)]
pub(crate) struct OpenSession {
    head: SessionHead,
    turns: Vec<Arc<Turn>>,
}

impl OpenSession {
    /// A new conversation on `profile`, opened at `now_ms`.
    pub(crate) fn new(profile: ModelProfileId, now_ms: u64) -> Self {
        Self {
            head: SessionHead {
                id: SessionId::new(Uuid::now_v7().to_string()),
                profile,
                created_at_ms: now_ms,
                updated_at_ms: now_ms,
            },
            turns: Vec::new(),
        }
    }

    pub(crate) fn id(&self) -> &SessionId {
        &self.head.id
    }

    /// Everything but the turns, as the store records it with a turn.
    pub(crate) fn head(&self) -> &SessionHead {
        &self.head
    }

    /// The turns so far, for the next turn's history: one pointer each.
    pub(crate) fn history(&self) -> Vec<Arc<Turn>> {
        self.turns.clone()
    }

    /// Adds `turn` on `profile` at `now_ms`.
    pub(crate) fn push(&mut self, turn: Turn, profile: ModelProfileId, now_ms: u64) {
        self.turns.push(Arc::new(turn));
        self.head.profile = profile;
        self.head.updated_at_ms = now_ms;
    }

    /// Marks activity at `now_ms`.
    pub(crate) fn touch(&mut self, now_ms: u64) {
        self.head.updated_at_ms = now_ms;
    }

    pub(crate) fn turn(&self, id: &TurnId) -> Option<&Turn> {
        self.turns
            .iter()
            .rev()
            .find(|turn| &turn.id == id)
            .map(|turn| &**turn)
    }

    /// The turn `id`, to change. Copied first only when an engine still
    /// reads it as history ([`Arc::make_mut`]): a first word heard after the
    /// turn's end, while the next turn runs.
    pub(crate) fn turn_mut(&mut self, id: &TurnId) -> Option<&mut Turn> {
        self.turns
            .iter_mut()
            .rev()
            .find(|turn| &turn.id == id)
            .map(Arc::make_mut)
    }

    /// The session as the protocol shows it (`history.get`).
    pub(crate) fn to_session(&self) -> Session {
        Session {
            id: self.head.id.clone(),
            turns: self.turns.iter().map(|turn| Turn::clone(turn)).collect(),
            profile: self.head.profile.clone(),
            created_at_ms: self.head.created_at_ms,
            updated_at_ms: self.head.updated_at_ms,
        }
    }
}

/// Records the conversations and reads the history back (EF-15).
///
/// A turn is recorded when it ends, and again when its first word is heard
/// after its end: one turn per write, never the whole session (JAR-9).
/// Writes run on a blocking thread, one at a time and in the order they
/// were asked, so a slow disk never delays a turn, its interruption or the
/// voice. Waiting writes are kept one per turn, the latest version of each
/// replacing the one before, so the queue holds at most one copy of each
/// turn not yet written, of this session and of those closed before it;
/// it has no limit of its own: a limit would drop a conversation. A write
/// that fails is kept and tried again, in its place, at the next record or
/// [`flush`](Self::flush): never in a loop, never lost while Jarvis runs.
pub struct SessionManager {
    store: Arc<dyn SessionStore>,
    writes: Arc<Writes>,
}

impl std::fmt::Debug for SessionManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionManager").finish_non_exhaustive()
    }
}

/// The writes waiting, and whether a task is writing them.
struct Writes {
    queue: Mutex<Queue>,
    /// `true` while nothing is waiting nor being written.
    idle: watch::Sender<bool>,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<(SessionHead, Turn)>,
    /// Writes that failed, oldest first, to try again.
    failed: Vec<(SessionHead, Turn)>,
    /// The task writing the queue, while there is one.
    writer: Option<JoinHandle<()>>,
}

impl Queue {
    /// Puts the failed writes back first, in their order, unless a newer
    /// version of the same turn already waits.
    fn retry_failed(&mut self) {
        for (session, turn) in std::mem::take(&mut self.failed).into_iter().rev() {
            if !self
                .waiting
                .iter()
                .any(|(_, waiting)| waiting.id == turn.id)
            {
                self.waiting.push_front((session, turn));
            }
        }
    }
}

impl SessionManager {
    /// A manager recording in `store`.
    pub fn new(store: Arc<dyn SessionStore>) -> Self {
        Self {
            store,
            writes: Arc::new(Writes {
                queue: Mutex::default(),
                idle: watch::Sender::new(true),
            }),
        }
    }

    /// Records `turn` of `session` in the background. A version of the same
    /// turn still waiting is replaced, in its place. Must be called inside
    /// the tokio runtime.
    pub(crate) fn record(&self, session: SessionHead, turn: Turn) {
        let mut queue = self.writes.queue.lock();
        queue.retry_failed();
        match queue
            .waiting
            .iter_mut()
            .find(|(_, waiting)| waiting.id == turn.id)
        {
            Some(waiting) => *waiting = (session, turn),
            None => queue.waiting.push_back((session, turn)),
        }
        self.start_writer(&mut queue);
    }

    /// Starts the writer unless one runs or nothing waits.
    fn start_writer(&self, queue: &mut Queue) {
        if queue.writer.is_none() && !queue.waiting.is_empty() {
            self.writes.idle.send_replace(false);
            let store = Arc::clone(&self.store);
            let writes = Arc::clone(&self.writes);
            queue.writer = Some(tokio::spawn(write_all(store, writes)));
        }
    }

    /// Returns once every turn recorded before the call is written, the
    /// failed ones tried once more (a failure again is logged and kept):
    /// before the history is read, and at the end of Jarvis, so the last
    /// answer is not lost. Must be called inside the tokio runtime.
    pub async fn flush(&self) {
        {
            let mut queue = self.writes.queue.lock();
            queue.retry_failed();
            self.start_writer(&mut queue);
        }
        // Waits for idle, which may come later than the writes asked before
        // this call: never sooner.
        let mut idle = self.writes.idle.subscribe();
        if idle.wait_for(|idle| *idle).await.is_err() {
            // The sender lives in `self.writes`: it cannot close meanwhile.
            tracing::debug!("the history writer closed");
        }
    }

    /// One page of the recorded sessions (`history.list`).
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the history cannot be read.
    pub async fn list(
        &self,
        query: Option<String>,
        after: Option<HistoryCursor>,
        limit: PageSize,
    ) -> Result<HistoryPage, StoreError> {
        let store = Arc::clone(&self.store);
        blocking(StoreError::Read, move || {
            store.list_sessions(&HistoryQuery {
                query: query.as_deref(),
                after: after.as_ref(),
                limit,
            })
        })
        .await
    }

    /// The recorded session `id` (`history.get`); `None` when it was never
    /// recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the history cannot be read.
    pub async fn load(&self, id: SessionId) -> Result<Option<Session>, StoreError> {
        let store = Arc::clone(&self.store);
        blocking(StoreError::Read, move || store.load_session(&id)).await
    }
}

/// Writes the waiting turns in order until none is left, then marks the
/// writes idle.
async fn write_all(store: Arc<dyn SessionStore>, writes: Arc<Writes>) {
    loop {
        let next = {
            let mut queue = writes.queue.lock();
            let Some(next) = queue.waiting.pop_front() else {
                // Under the lock that `record` takes: a turn recorded from
                // now on starts a new writer.
                queue.writer = None;
                writes.idle.send_replace(true);
                return;
            };
            next
        };
        let (session, turn) = next;
        let turn_id = turn.id.clone();
        let store = Arc::clone(&store);
        // The turn comes back with the result: kept for a retry, not copied.
        let written = tokio::task::spawn_blocking(move || {
            let result = store.save_turn(&session, &turn);
            (session, turn, result)
        })
        .await;
        match written {
            Ok((_, _, Ok(()))) => {}
            Ok((session, turn, Err(err))) => {
                // No content in the log (ENF-10).
                tracing::error!(
                    turn_id = %turn_id.as_str(),
                    error = %err,
                    "cannot record the turn: tried again at the next record"
                );
                writes.queue.lock().failed.push((session, turn));
            }
            // A panic in the store: the turn went with its thread.
            Err(err) => {
                tracing::error!(turn_id = %turn_id.as_str(), error = %err, "the turn's record panicked");
            }
        }
    }
}

/// Runs `work` on a blocking thread. A panic there is a failure (`fail`),
/// not a panic of the caller.
async fn blocking<T: Send + 'static>(
    fail: fn(String) -> StoreError,
    work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|err| Err(fail(err.to_string())))
}
