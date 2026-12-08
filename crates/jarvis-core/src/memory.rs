//! [`Memory`]: Jarvis's long-term local memory (EF-29, spec §6.2's
//! `MemoryStore`). It keeps the requests of a conversation when the
//! conversation closes (`SessionManager --> MemoryStore : extraction à la
//! clôture`, ADR-0039), recalls the most relevant ones for each turn
//! (`AgentLoop --> MemoryStore : rappel du contexte`), and lists and erases
//! them for the settings (`memory.list`, `memory.forget`, `memory.clear`).
//!
//! The items live behind the [`MemoryStore`] port, which `jarvis-storage`
//! implements: the core holds no SQL (ADR-0012, ADR-0015).

use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use jarvis_protocol::{
    CommandError, CommandOutcome, MEMORY_ITEM_MAX_BYTES, MemoryCursor, MemoryId, MemoryItem,
    MemoryKind, MemoryStore, PageSize, SessionId, StoreError, Turn, TurnStatus, UserInput,
};
use parking_lot::Mutex;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::direct_command::DirectCommand;
use crate::sessions::read;

/// Items recalled for a turn, at most.
///
/// **Proposed** (JAR-10), to be confirmed by the human: LangChain's
/// retriever default (`VectorStore.as_retriever`, `k = 4`). Four items of at
/// most [`MEMORY_ITEM_MAX_BYTES`] bytes add at most about 540 tokens to the
/// system prompt (AGENTS.md's count, 1 token per 3 bytes).
pub(crate) const RECALL_K: usize = 4;

/// The memory: its items behind the store, and the user's switch (« Se
/// souvenir de mes demandes », `CoreSettings::memory`).
pub struct Memory {
    store: Arc<dyn MemoryStore>,
    /// Off, nothing new is kept and nothing is recalled; the items kept stay
    /// listed and erasable. Set by the orchestrator from the settings in
    /// use, at start and at each `settings.update`.
    enabled: AtomicBool,
    /// Items whose write failed, written with the next session kept: never
    /// in a loop, never lost while Jarvis runs. Not bounded, on purpose: it
    /// grows by one conversation's requests per close, and only while the
    /// store fails (AGENTS.md, « A background write that fails is kept for
    /// a retry »).
    failed: Mutex<Vec<MemoryItem>>,
    /// The keeps started and not awaited yet: owned here, awaited by
    /// [`flush`](Self::flush) and the commands, which read what was kept
    /// before them.
    pending: Mutex<Vec<JoinHandle<()>>>,
    /// Held by one [`flush`](Self::flush) at a time: a caller that arrives
    /// while another awaits the same keeps waits for them too, instead of
    /// clearing or listing behind them (JAR-203).
    flushing: AsyncMutex<()>,
}

impl std::fmt::Debug for Memory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Memory")
            .field("enabled", &self.is_enabled())
            .finish_non_exhaustive()
    }
}

impl Memory {
    /// A memory kept in `store`; on until the orchestrator reads the
    /// settings.
    pub fn new(store: Arc<dyn MemoryStore>) -> Self {
        Self {
            store,
            enabled: AtomicBool::new(true),
            failed: Mutex::default(),
            pending: Mutex::default(),
            flushing: AsyncMutex::new(()),
        }
    }

    /// Turns the memory on or off (`CoreSettings::memory`).
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    /// Whether the memory keeps and recalls.
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Keeps the requests of the closed session `session` in the
    /// background, once `before` is done (the history's writes, so each item
    /// names a recorded session): the caller, the close of a conversation,
    /// never waits for the disk, nor does the voice behind it. The requests
    /// are chosen now (see [`requests`]); nothing when the memory is off.
    /// Must be called inside the tokio runtime.
    pub(crate) fn keep_after(
        self: &Arc<Self>,
        before: impl Future<Output = ()> + Send + 'static,
        session: &SessionId,
        turns: &[Arc<Turn>],
    ) {
        if !self.is_enabled() {
            return;
        }
        let items = requests(session, turns);
        if items.is_empty() {
            return;
        }
        let memory = Arc::clone(self);
        // Spawn and record the keep under the lock `flush` takes, so a keep
        // that starts before a flush is in the list it awaits, never between
        // its take and its record (JAR-203).
        let mut pending = self.pending.lock();
        pending.retain(|task| !task.is_finished());
        let task = tokio::spawn(async move {
            before.await;
            memory.keep(items).await;
        });
        pending.push(task);
    }

    /// Writes `items`, after those whose write failed before. A failure is
    /// logged and keeps them all for the next try.
    async fn keep(&self, items: Vec<MemoryItem>) {
        let mut all = std::mem::take(&mut *self.failed.lock());
        all.extend(items);
        let store = Arc::clone(&self.store);
        // The items come back with the result: kept for a retry, not copied.
        let written = tokio::task::spawn_blocking(move || {
            let result = store.remember(&all);
            (all, result)
        })
        .await;
        match written {
            Ok((_, Ok(()))) => {}
            Ok((all, Err(err))) => {
                // No content in the log (ENF-10).
                tracing::error!(
                    error = %err,
                    "cannot remember the conversation's requests: tried again at the next close"
                );
                let mut failed = self.failed.lock();
                // Older first, as they were asked.
                let newer = std::mem::replace(&mut *failed, all);
                failed.extend(newer);
            }
            // A panic in the store: the items went with its thread.
            Err(err) => tracing::error!(error = %err, "the memory's write panicked"),
        }
    }

    /// Returns once every keep started before the call is done: the
    /// commands call it, and so does the end of Jarvis, so the last
    /// conversation is kept. Callers that arrive together wait for the same
    /// keeps: one flush at a time, and each drains the keeps recorded before
    /// it, so no caller clears or lists behind a write another is awaiting
    /// (JAR-203). Must be called inside the tokio runtime.
    pub async fn flush(&self) {
        let _flushing = self.flushing.lock().await;
        loop {
            let pending = std::mem::take(&mut *self.pending.lock());
            if pending.is_empty() {
                return;
            }
            for task in pending {
                if let Err(err) = task.await {
                    tracing::error!(error = %err, "a keep of the memory panicked");
                }
            }
        }
    }

    /// The items most relevant to `request`, at most four (`RECALL_K`); none when
    /// the memory is off or cannot be read (logged): a turn never fails for
    /// its memory, and never waits for a keep under way.
    pub async fn recall(&self, request: &str) -> Vec<MemoryItem> {
        if !self.is_enabled() || request.trim().is_empty() {
            return Vec::new();
        }
        let store = Arc::clone(&self.store);
        let request = request.to_owned();
        read(move || store.recall(&request, RECALL_K))
            .await
            .unwrap_or_else(|err| {
                tracing::warn!(error = %err, "cannot recall the memory: the turn goes on without it");
                Vec::new()
            })
    }

    /// Keeps one preference the model remembered during a turn
    /// (`memory.remember`, JAR-177): `false` when the memory is off, so the
    /// caller says nothing was kept. A failed write is an error, never a
    /// silent loss.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    pub(crate) async fn remember_preference(
        &self,
        text: String,
        now_ms: u64,
    ) -> Result<bool, StoreError> {
        if !self.is_enabled() {
            return Ok(false);
        }
        let item = MemoryItem {
            id: MemoryId::new(Uuid::now_v7().to_string()),
            kind: MemoryKind::Preference,
            content: text,
            source_session: None,
            created_at_ms: now_ms,
        };
        let store = Arc::clone(&self.store);
        tokio::task::spawn_blocking(move || store.remember(std::slice::from_ref(&item)))
            .await
            .map_err(|err| StoreError::Write(err.to_string()))??;
        Ok(true)
    }

    /// One page of the items, newest first (`memory.list`), once the keeps
    /// started before are done.
    pub async fn list(&self, after: Option<MemoryCursor>, limit: PageSize) -> CommandOutcome {
        self.flush().await;
        let store = Arc::clone(&self.store);
        match read(move || store.list(after.as_ref(), limit)).await {
            Ok(page) => CommandOutcome::Memory {
                items: page.items,
                total: page.total,
                next: page.next,
            },
            Err(err) => unavailable(&err),
        }
    }

    /// Erases the item `id` (`memory.forget`).
    pub async fn forget(&self, id: MemoryId) -> CommandOutcome {
        self.flush().await;
        let store = Arc::clone(&self.store);
        let asked = id.clone();
        match read(move || store.forget(&asked)).await {
            Ok(true) => CommandOutcome::Accepted,
            Ok(false) => CommandOutcome::Rejected {
                error: CommandError::UnknownMemoryItem { id },
            },
            Err(err) => unavailable(&err),
        }
    }

    /// Erases every item (`memory.clear`), those whose write failed and
    /// waits included: nothing kept before the command comes back after it.
    pub async fn clear(&self) -> CommandOutcome {
        self.flush().await;
        self.failed.lock().clear();
        let store = Arc::clone(&self.store);
        match read(move || store.clear()).await {
            Ok(()) => CommandOutcome::Accepted,
            Err(err) => unavailable(&err),
        }
    }
}

/// The requests of `turns` worth keeping: typed or said (not a notice nor a
/// plugin's action), answered to their end (an interrupted or failed one
/// may be a misunderstanding), not a direct command (« oui », « plus
/// court »: the model may have answered one, it is not a request to
/// recall), at most [`MEMORY_ITEM_MAX_BYTES`] bytes, each once, spaces
/// collapsed. Each is dated by its turn's end, so the latest request of a
/// conversation is listed first.
fn requests(session: &SessionId, turns: &[Arc<Turn>]) -> Vec<MemoryItem> {
    let mut seen = HashSet::new();
    turns
        .iter()
        .filter(|turn| turn.status == TurnStatus::Done)
        .filter_map(|turn| match &turn.input {
            UserInput::Text { text } | UserInput::Voice { text, .. } => Some((
                text.split_whitespace().collect::<Vec<_>>().join(" "),
                turn.ended_at_ms.unwrap_or(turn.started_at_ms),
            )),
            UserInput::Action { .. } | UserInput::Notice { .. } => None,
        })
        .filter(|(text, _)| {
            !text.is_empty()
                && text.len() <= MEMORY_ITEM_MAX_BYTES
                && DirectCommand::recognize(text).is_none()
        })
        .filter(|(text, _)| seen.insert(text.clone()))
        .map(|(content, at)| MemoryItem {
            id: MemoryId::new(Uuid::now_v7().to_string()),
            kind: MemoryKind::Request,
            content,
            source_session: Some(session.clone()),
            created_at_ms: at,
        })
        .collect()
}

/// The memory failed: logged, and refused without the reason.
fn unavailable(err: &StoreError) -> CommandOutcome {
    tracing::error!(error = %err, "cannot read or change the memory");
    CommandOutcome::Rejected {
        error: CommandError::MemoryUnavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{Lang, TurnId};

    fn turn(id: &str, input: UserInput, status: TurnStatus, ended_at_ms: u64) -> Arc<Turn> {
        Arc::new(Turn {
            id: TurnId::new(id),
            session_id: SessionId::new("s1"),
            input,
            lang: Lang::Fr,
            output: String::new(),
            status,
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            latency: None,
            started_at_ms: 0,
            ended_at_ms: Some(ended_at_ms),
        })
    }

    fn text(text: &str) -> UserInput {
        UserInput::Text { text: text.into() }
    }

    #[test]
    fn keeps_each_request_answered_to_its_end_once() {
        let long = "é".repeat(MEMORY_ITEM_MAX_BYTES / 2 + 1);
        let fits = "é".repeat(MEMORY_ITEM_MAX_BYTES / 2);
        let done = |id, input| turn(id, input, TurnStatus::Done, 10);
        let turns = [
            turn("t1", text("  mets   du jazz "), TurnStatus::Done, 1),
            done("t2", text("mets du jazz")),
            turn("t3", text("éteins tout"), TurnStatus::Interrupted, 3),
            turn("t4", text("envoie le mail"), TurnStatus::Failed, 4),
            done(
                "t5",
                UserInput::Notice {
                    plugin_id: None,
                    text: "rappel".into(),
                },
            ),
            done("t6", text("   ")),
            done("t7", text(&long)),
            done("t8", text("oui")),
            done("t9", text("Plus court.")),
            turn("t10", text(&fits), TurnStatus::Done, 7),
        ];
        let items = requests(&SessionId::new("s1"), &turns);
        let kept: Vec<(&str, u64)> = items
            .iter()
            .map(|item| (item.content.as_str(), item.created_at_ms))
            .collect();
        assert_eq!(kept, [("mets du jazz", 1), (fits.as_str(), 7)]);
        assert!(items.iter().all(|item| item.kind == MemoryKind::Request
            && item.source_session == Some(SessionId::new("s1"))));
        assert_ne!(items[0].id, items[1].id);
    }

    /// A `clear` that arrives while a `list` waits for a keep must wait for
    /// that keep: clearing the store before the write lands lets the
    /// memories come back (JAR-203).
    #[tokio::test]
    async fn a_clear_waits_for_the_write_a_list_is_awaiting() {
        use std::task::Poll;
        use std::time::Duration;

        use jarvis_protocol::mock::MockMemoryStore;
        use tokio::sync::Notify;

        let store = Arc::new(MockMemoryStore::new());
        let memory = Arc::new(Memory::new(store.clone()));
        // Hold the keep before its write, as a slow history does.
        let release = Arc::new(Notify::new());
        let held = Arc::clone(&release);
        memory.keep_after(
            async move { held.notified().await },
            &SessionId::new("s1"),
            &[turn("t1", text("mets du jazz"), TurnStatus::Done, 1)],
        );

        // The list takes the keep to be written and waits for it.
        let mut list = std::pin::pin!(memory.list(None, PageSize::MAX));
        let first = std::future::poll_fn(|cx| Poll::Ready(list.as_mut().poll(cx))).await;
        assert!(first.is_pending());

        // A clear, arriving now, must not answer while that write runs.
        let mut clearing = {
            let memory = Arc::clone(&memory);
            tokio::spawn(async move { memory.clear().await })
        };
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut clearing)
                .await
                .is_err(),
            "the clear answered before the write a list was awaiting"
        );

        release.notify_one();
        list.await;
        assert_eq!(clearing.await.unwrap(), CommandOutcome::Accepted);
        assert_eq!(store.items(), []);
    }

    /// A preference the model remembered is kept under its own kind, dated
    /// by the clock, and recalled by its words as a request is (JAR-177).
    #[tokio::test]
    async fn a_remembered_preference_is_kept_with_its_kind_and_recalled() {
        use jarvis_protocol::mock::MockMemoryStore;

        let store = Arc::new(MockMemoryStore::new());
        let memory = Memory::new(store.clone());
        assert_eq!(
            memory
                .remember_preference("je préfère les réponses courtes".to_owned(), 7)
                .await,
            Ok(true)
        );
        let kept = store.items();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].kind, MemoryKind::Preference);
        assert_eq!(kept[0].content, "je préfère les réponses courtes");
        assert_eq!(kept[0].created_at_ms, 7);
        assert_eq!(
            memory.recall("des réponses courtes").await,
            kept,
            "a preference is recalled like a request"
        );
    }

    #[tokio::test]
    async fn a_memory_that_is_off_keeps_no_preference() {
        use jarvis_protocol::mock::MockMemoryStore;

        let store = Arc::new(MockMemoryStore::new());
        let memory = Memory::new(store.clone());
        memory.set_enabled(false);
        assert_eq!(
            memory.remember_preference("sois bref".to_owned(), 7).await,
            Ok(false)
        );
        assert_eq!(store.items(), []);
    }

    #[tokio::test]
    async fn a_preference_the_store_refuses_is_an_error() {
        use jarvis_protocol::mock::MockMemoryStore;

        let store = Arc::new(MockMemoryStore::new());
        store.fail(true);
        let memory = Memory::new(store);
        assert!(
            memory
                .remember_preference("sois bref".to_owned(), 7)
                .await
                .is_err()
        );
    }
}
