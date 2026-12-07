//! Sessions (EF-15, EF-26, EF-27): the conversation in progress
//! ([`OpenSession`]) and the [`SessionManager`], which records each turn
//! through the [`SessionStore`] port and reads the history back.
//!
//! The core holds no SQL: `jarvis-storage` implements the port, the
//! application wires it (ADR-0012, ADR-0039).

use std::collections::VecDeque;
use std::sync::Arc;

use jarvis_protocol::{
    HistoryCursor, HistoryPage, HistoryQuery, ModelProfileId, PageSize, Session, SessionHead,
    SessionId, SessionStore, StoreError, Turn, TurnId, TurnStatus,
};
use parking_lot::Mutex;
use tokio::sync::watch;
use uuid::Uuid;

/// The conversation in progress: its turns are shared with the engine, which
/// reads them as history ([`TurnContext::history`](jarvis_protocol::TurnContext::history))
/// without copying their text.
#[derive(Debug)]
pub(crate) struct OpenSession {
    head: SessionHead,
    turns: Vec<Arc<Turn>>,
}

impl OpenSession {
    /// The recorded conversation `session`, open again (`history.resume`):
    /// its turns are moved behind pointers, never copied, and the next turn
    /// reads them as history.
    pub(crate) fn resumed(session: Session) -> Self {
        Self {
            head: SessionHead {
                id: session.id,
                profile: session.profile,
                created_at_ms: session.created_at_ms,
                updated_at_ms: session.updated_at_ms,
            },
            turns: session.turns.into_iter().map(Arc::new).collect(),
        }
    }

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

    /// The turn `id`, shared: a record of it copies a pointer.
    pub(crate) fn turn(&self, id: &TurnId) -> Option<&Arc<Turn>> {
        self.turns.iter().rev().find(|turn| &turn.id == id)
    }

    /// The last turn that answered something, shared: « répète » reads it
    /// again (JAR-114).
    pub(crate) fn last_answer(&self) -> Option<Arc<Turn>> {
        self.turns
            .iter()
            .rev()
            .find(|turn| !turn.output.trim().is_empty())
            .cloned()
    }

    /// The turn not ended yet, if any: the last one, while it runs or waits
    /// on a card.
    pub(crate) fn running(&self) -> Option<&TurnId> {
        self.turns
            .last()
            .filter(|turn| {
                matches!(
                    turn.status,
                    TurnStatus::Running | TurnStatus::WaitingPermission
                )
            })
            .map(|turn| &turn.id)
    }

    /// Whether the conversation has a turn yet: an empty one is not shown.
    pub(crate) fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// Whether a turn answered something yet.
    pub(crate) fn has_answer(&self) -> bool {
        self.turns.iter().any(|turn| !turn.output.trim().is_empty())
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

    /// The session as it stands, one pointer per turn: taken under a lock,
    /// turned into a [`Session`] after it.
    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            head: self.head.clone(),
            turns: self.history(),
        }
    }
}

/// An [`OpenSession`] as it stood, its turns shared.
pub(crate) struct Snapshot {
    head: SessionHead,
    turns: Vec<Arc<Turn>>,
}

impl Snapshot {
    pub(crate) fn id(&self) -> &SessionId {
        &self.head.id
    }

    /// The session as the protocol shows it (`history.get`): copies the
    /// turns, so call it outside any lock.
    pub(crate) fn into_session(self) -> Session {
        Session {
            id: self.head.id,
            turns: self.turns.iter().map(|turn| Turn::clone(turn)).collect(),
            profile: self.head.profile,
            created_at_ms: self.head.created_at_ms,
            updated_at_ms: self.head.updated_at_ms,
        }
    }
}

/// Records the conversations, reads the history back and deletes from it
/// (EF-15).
///
/// A turn is recorded when it ends, and again when its first word is heard
/// after its end: one turn per write, never the whole session (JAR-9).
/// Writes run on a blocking thread, one at a time and in the order they
/// were asked, so a slow disk never delays a turn, its interruption or the
/// voice. Waiting writes are kept one per turn, the latest version of each
/// replacing the one before, so the queue holds at most one copy of each
/// turn not yet written, of this session and of those closed before it;
/// it has no limit of its own: a limit would drop a conversation. A write
/// that fails goes back to the head of the queue and stops the writer, so
/// no later turn overtakes it (the store places a turn and takes the
/// session's preview in the order of the writes); the next record or
/// [`flush`](Self::flush) tries it again: never in a loop, never lost while
/// Jarvis runs.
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
    /// `true` while no writer runs (a failed write may still wait); changed
    /// only under `queue`'s lock.
    idle: watch::Sender<bool>,
}

/// What the writer has to do, and the sessions being deleted.
#[derive(Default)]
struct Queue {
    /// One entry per turn, its turn shared with the session. Not bounded,
    /// on purpose: it grows by one turn per request, at the pace of speech,
    /// and only while the store fails; a turn dropped to bound it would be
    /// lost from the history for good (AGENTS.md, « A background write that
    /// fails is kept for a retry »).
    waiting: VecDeque<(SessionHead, Arc<Turn>)>,
    /// The sessions [`SessionManager::delete`] is deleting: a write of
    /// theirs that fails meanwhile is dropped, not kept for a retry that
    /// would record them again. One entry per delete under way.
    deleting: Vec<SessionId>,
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
    pub(crate) fn record(&self, session: SessionHead, turn: Arc<Turn>) {
        let mut queue = self.writes.queue.lock();
        match queue
            .waiting
            .iter_mut()
            .find(|(_, queued)| queued.id == turn.id)
        {
            Some(queued) => *queued = (session, turn),
            None => queue.waiting.push_back((session, turn)),
        }
        self.start_writer(&queue);
    }

    /// Starts the writer unless one runs or nothing waits; `queue` is
    /// locked.
    fn start_writer(&self, queue: &Queue) {
        if *self.writes.idle.borrow() && !queue.waiting.is_empty() {
            self.writes.idle.send_replace(false);
            tokio::spawn(write_all(Arc::clone(&self.store), Arc::clone(&self.writes)));
        }
    }

    /// Returns once every turn recorded before the call is written, the
    /// failed ones tried once more (a failure again is logged and kept):
    /// the history's reads call it, and so does the end of Jarvis, so the
    /// last answer is not lost. Must be called inside the tokio runtime.
    pub async fn flush(&self) {
        self.start_writer(&self.writes.queue.lock());
        // Waits for idle, which may come later than the writes asked before
        // this call: never sooner.
        let mut idle = self.writes.idle.subscribe();
        if idle.wait_for(|idle| *idle).await.is_err() {
            // The sender lives in `self.writes`: it cannot close meanwhile.
            tracing::debug!("the history writer closed");
        }
    }

    /// One page of the recorded sessions (`history.list`), once the
    /// writes asked before are done: a session closed a moment ago is read
    /// whole.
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
        self.flush().await;
        let store = Arc::clone(&self.store);
        read(move || {
            store.list_sessions(&HistoryQuery {
                query: query.as_deref(),
                after: after.as_ref(),
                limit,
            })
        })
        .await
    }

    /// The recorded session `id` (`history.get`), once the writes asked
    /// before are done; `None` when it was never recorded.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the history cannot be read.
    pub async fn load(&self, id: SessionId) -> Result<Option<Session>, StoreError> {
        self.flush().await;
        let store = Arc::clone(&self.store);
        read(move || store.load_session(&id)).await
    }

    /// Deletes the recorded session `id` and its turns (`history.delete`);
    /// `false` when it was never recorded. Its writes still waiting are
    /// dropped, and the one being written, if any, ends first: no turn of
    /// it is recorded again after the delete. The caller closes it first
    /// when it is the open one: a turn recorded later would bring it back.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the history cannot be changed.
    pub async fn delete(&self, id: SessionId) -> Result<bool, StoreError> {
        {
            let mut queue = self.writes.queue.lock();
            queue.waiting.retain(|(session, _)| session.id != id);
            queue.deleting.push(id.clone());
        }
        // The write under way, of this session or another, ends first.
        self.flush().await;
        let store = Arc::clone(&self.store);
        let target = id.clone();
        let deleted = tokio::task::spawn_blocking(move || store.delete_session(&target))
            .await
            .unwrap_or_else(|err| Err(StoreError::Write(err.to_string())));
        let mut queue = self.writes.queue.lock();
        if let Some(at) = queue.deleting.iter().position(|deleting| *deleting == id) {
            queue.deleting.swap_remove(at);
        }
        deleted
    }
}

/// Writes the waiting turns in order until none is left, then marks the
/// writes idle.
async fn write_all(store: Arc<dyn SessionStore>, writes: Arc<Writes>) {
    loop {
        let (session, turn) = {
            let mut queue = writes.queue.lock();
            let Some(next) = queue.waiting.pop_front() else {
                // Under the lock that `record` takes: a turn recorded from
                // now on starts a new writer.
                writes.idle.send_replace(true);
                return;
            };
            next
        };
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
                let mut queue = writes.queue.lock();
                // A newer version recorded meanwhile replaces this one, and
                // a session being deleted keeps none.
                let newer = queue.waiting.iter().any(|(_, queued)| queued.id == turn.id);
                if !newer && !queue.deleting.contains(&session.id) {
                    queue.waiting.push_front((session, turn));
                }
                // Under the lock that `record` takes, as when none is left.
                writes.idle.send_replace(true);
                return;
            }
            // A panic in the store: the turn went with its thread.
            Err(err) => {
                tracing::error!(turn_id = %turn_id.as_str(), error = %err, "the turn's record panicked");
            }
        }
    }
}

/// Runs a read of the store on a blocking thread. A panic there is a
/// failure to read, not a panic of the caller.
async fn read<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, StoreError> + Send + 'static,
) -> Result<T, StoreError> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|err| Err(StoreError::Read(err.to_string())))
}
