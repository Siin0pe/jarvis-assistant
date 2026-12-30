//! [`Memory`]: Jarvis's long-term local memory (EF-29, spec §6.2's
//! `MemoryStore`). It keeps the requests of a conversation when the
//! conversation closes (`SessionManager --> MemoryStore : extraction à la
//! clôture`, ADR-0039), recalls the most relevant ones for each turn
//! (`AgentLoop --> MemoryStore : rappel du contexte`), and lists, corrects
//! and erases them for the settings (`memory.list`, `memory.update`,
//! `memory.forget`, `memory.clear`).
//!
//! The items live behind the [`MemoryStore`] port, which `jarvis-storage`
//! implements: the core holds no SQL (ADR-0012, ADR-0015).

use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::{
    CommandError, CommandOutcome, Lang, MemoryCursor, MemoryId, MemoryItem, MemoryKind,
    MemoryRewrite, MemoryStore, PageSize, SessionId, StoreError, Timestamp, Turn, TurnStatus,
    UserInput,
};
use parking_lot::Mutex;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::direct_command::{DirectCommand, without_hesitations, without_name, words};
use crate::memory_tool;
use crate::sessions::{blocking, read};

mod text;

pub(crate) use text::{
    PREFERENCE_MAX_CHARS, TASK_MAX_CHARS, TaskRefusal, TextRefusal, memory_task, memory_text,
    procedure_fits,
};

/// Items recalled for a turn, at most.
///
/// LangChain's retriever default (`VectorStore.as_retriever`, `k = 4`).
/// Four items of at most
/// [`MEMORY_ITEM_MAX_BYTES`](jarvis_protocol::MEMORY_ITEM_MAX_BYTES) bytes, a
/// procedure's task name besides, stay within the system prompt's budget,
/// which a test of `agent::prompt` holds.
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
    /// The generation of the items kept: incremented by each
    /// [`clear`](Self::clear) that succeeds. A write records the generation
    /// it was asked under, and its write to the store is dropped when it
    /// reaches it under a newer one, so a write a clear did not await cannot
    /// bring an item back.
    generation: AtomicU64,
    /// Held around each change of the store, a write or a clear: the one
    /// never interleaves with the other, so a write checks its generation
    /// against the store it is about to change. A `tokio` lock, because it
    /// is held across the blocking call it orders.
    changing: AsyncMutex<()>,
    /// Held by one [`flush`](Self::flush) at a time: a caller that arrives
    /// while another awaits the same keeps waits for them too, instead of
    /// clearing or listing behind them.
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
            generation: AtomicU64::new(0),
            changing: AsyncMutex::new(()),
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
        // The generation this keep is asked under: a clear that runs after
        // this point drops its write.
        let generation = self.generation.load(Ordering::SeqCst);
        let memory = Arc::clone(self);
        // Spawn and record the keep under the lock `flush` takes, so a keep
        // that starts before a flush is in the list it awaits, never between
        // its take and its record.
        let mut pending = self.pending.lock();
        pending.retain(|task| !task.is_finished());
        let task = tokio::spawn(async move {
            before.await;
            memory.keep(items, generation).await;
        });
        pending.push(task);
    }

    /// Writes `items`, after those whose write failed before, unless the
    /// memory was cleared since they were asked (their `generation` is
    /// older): they must not come back. A failure is logged and
    /// keeps them all for the next try.
    async fn keep(&self, items: Vec<MemoryItem>, generation: u64) {
        // Serialized with a clear: the generation is checked against the
        // store the write is about to change, never a store a clear is
        // already erasing.
        let _changing = self.changing.lock().await;
        if self.generation.load(Ordering::SeqCst) != generation {
            // A clear erased these requests: written now, they would come
            // back after it.
            return;
        }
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
    /// it, so no caller clears or lists behind a write another is awaiting.
    /// Must be called inside the tokio runtime.
    pub async fn flush(&self) {
        let _flushing = self.flushing.lock().await;
        self.drain().await;
    }

    /// Awaits the keeps recorded so far, and those recorded meanwhile, so
    /// what a [`clear`](Self::clear) has taken at its start is never left to
    /// write behind it.
    async fn drain(&self) {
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

    /// The user's preferences and the past requests most relevant to
    /// `request`, at most four (`RECALL_K`); none when
    /// the memory is off or cannot be read (logged): a turn never fails for
    /// its memory, and never waits for a keep under way.
    pub async fn recall(&self, request: &str) -> Vec<MemoryItem> {
        let request = without_the_name(request);
        if !self.is_enabled() || request.is_empty() {
            return Vec::new();
        }
        let store = Arc::clone(&self.store);
        read(move || store.recall(&request, RECALL_K))
            .await
            .unwrap_or_else(|err| {
                tracing::warn!(error = %err, "cannot recall the memory: the turn goes on without it");
                Vec::new()
            })
    }

    /// Keeps one preference the model remembered during a turn
    /// (`memory.remember`): `false` when the memory is off, so the
    /// caller says nothing was kept. A failed write is an error, never a
    /// silent loss.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    pub(crate) async fn remember_preference(
        &self,
        text: String,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        self.remember_item(MemoryItem {
            id: MemoryId::new(Uuid::now_v7().to_string()),
            kind: MemoryKind::Preference,
            content: text,
            task: None,
            source_session: None,
            created_at_ms: now,
        })
        .await
    }

    /// Keeps one procedure the user taught during a turn (`memory.remember`
    /// with `task`): `false` when the memory is off. Replaces any earlier
    /// procedure for the same task in place.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    pub(crate) async fn remember_procedure(
        &self,
        task: String,
        steps: String,
        now: Timestamp,
    ) -> Result<bool, StoreError> {
        self.remember_item(MemoryItem {
            id: MemoryId::new(Uuid::now_v7().to_string()),
            kind: MemoryKind::Procedure,
            content: steps,
            task: Some(task),
            source_session: None,
            created_at_ms: now,
        })
        .await
    }

    /// Writes `item` under the generation shared with [`clear`](Self::clear),
    /// serialized by `changing` so a clear asked meanwhile drops an older write.
    async fn remember_item(&self, item: MemoryItem) -> Result<bool, StoreError> {
        if !self.is_enabled() {
            return Ok(false);
        }
        // The generation this item is asked under: a clear that runs
        // after this point drops the write. Serialized with the
        // clear so the check and the write see the same store.
        let generation = self.generation.load(Ordering::SeqCst);
        let _changing = self.changing.lock().await;
        if self.generation.load(Ordering::SeqCst) != generation {
            // The user cleared the memory while this item was on its
            // way: it was asked before the clear, so it must not come back.
            return Ok(true);
        }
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

    /// Corrects the text of the item `id` (`memory.update`), under the
    /// limits of a new one, once the keeps started before are done. The old
    /// text also leaves the failed writes, or the next close would bring it
    /// back. A refusal is worded in `lang`, the setting's.
    pub async fn update(&self, id: MemoryId, content: String, lang: Lang) -> CommandOutcome {
        let _flushing = self.flushing.lock().await;
        self.drain().await;
        let _changing = self.changing.lock().await;
        let store = Arc::clone(&self.store);
        let asked = id.clone();
        let old = match read(move || store.item(&asked)).await {
            Ok(Some(old)) => old,
            Ok(None) => return unknown(id),
            Err(err) => return unavailable(&err),
        };
        let checked = memory_text(old.kind, &content).and_then(|content| {
            if let Some(task) = old.task.as_deref() {
                procedure_fits(task, &content)?;
            }
            Ok(content)
        });
        let content = match checked {
            Ok(content) => content,
            Err(refusal) => {
                return rejected(CommandError::InvalidArgument {
                    reason: refusal.for_user(old.kind, lang),
                });
            }
        };
        let changed = content != old.content;
        let store = Arc::clone(&self.store);
        let asked = id.clone();
        let write = move || store.update(&asked, &content);
        match blocking(write, StoreError::Write).await {
            Ok(MemoryRewrite::Done) => {
                if changed && old.kind != MemoryKind::Procedure {
                    self.drop_failed(&old.content);
                }
                CommandOutcome::Accepted
            }
            Ok(MemoryRewrite::Unknown) => unknown(id),
            Ok(MemoryRewrite::Duplicate) => rejected(CommandError::MemoryItemExists),
            Err(err) => unavailable(&err),
        }
    }

    /// Drops `text` from the failed writes: corrected or forgotten, it must
    /// not be written back. Called under `changing`.
    fn drop_failed(&self, text: &str) {
        self.failed.lock().retain(|item| item.content != text);
    }

    /// Erases the item `id` (`memory.forget`), its text also leaving the
    /// failed writes, under the same locks as [`update`](Self::update).
    pub async fn forget(&self, id: MemoryId) -> CommandOutcome {
        let _flushing = self.flushing.lock().await;
        self.drain().await;
        let _changing = self.changing.lock().await;
        let store = Arc::clone(&self.store);
        let asked = id.clone();
        let erase = move || -> Result<_, StoreError> {
            let item = store.item(&asked)?;
            Ok(if store.forget(&asked)? { item } else { None })
        };
        match blocking(erase, StoreError::Write).await {
            Ok(Some(old)) => {
                if old.kind != MemoryKind::Procedure {
                    self.drop_failed(&old.content);
                }
                CommandOutcome::Accepted
            }
            Ok(None) => unknown(id),
            Err(err) => unavailable(&err),
        }
    }

    /// Erases every item (`memory.clear`), those whose write failed and
    /// those still on their way included: nothing kept before the command
    /// comes back after it. The serialization is held from the drain through
    /// the erasure, and the generation it leaves drops every write that was
    /// asked before it but reaches the store afterwards.
    pub async fn clear(&self) -> CommandOutcome {
        let _flushing = self.flushing.lock().await;
        self.drain().await;
        let _changing = self.changing.lock().await;
        let store = Arc::clone(&self.store);
        match read(move || store.clear()).await {
            Ok(()) => {
                // The store is erased: every write asked under an older
                // generation is dropped rather than landing after it, and
                // what failed before is erased with it.
                self.generation.fetch_add(1, Ordering::SeqCst);
                *self.failed.lock() = Vec::new();
                CommandOutcome::Accepted
            }
            Err(err) => unavailable(&err),
        }
    }
}

/// The requests of `turns` worth keeping: typed or said (not a notice nor a
/// plugin's action), answered to their end (an interrupted or failed one
/// may be a misunderstanding), not a direct command (« oui », « plus
/// court »: the model may have answered one, it is not a request to
/// recall), more than Jarvis's name, a text [`memory_text`] takes, each once. A turn that asked to
/// teach a procedure is left out, whatever became of the call: recalled as a
/// request, its words would still be followed after the procedure was
/// refused, corrected or forgotten. Each is dated by its turn's end, so the
/// latest request of a conversation is listed first.
fn requests(session: &SessionId, turns: &[Arc<Turn>]) -> Vec<MemoryItem> {
    let mut seen = HashSet::new();
    turns
        .iter()
        .filter(|turn| turn.status == TurnStatus::Done)
        .filter(|turn| !turn.tool_calls.iter().any(memory_tool::is_procedure))
        .filter_map(|turn| match &turn.input {
            UserInput::Text { text, .. } | UserInput::Voice { text, .. } => Some((
                memory_text(MemoryKind::Request, text).ok()?,
                turn.ended_at_ms.unwrap_or(turn.started_at_ms),
            )),
            UserInput::Action { .. } | UserInput::Notice { .. } => None,
        })
        .filter(|(text, _)| DirectCommand::recognize(text).is_none())
        .filter(|(text, _)| !without_name(&without_hesitations(text)).is_empty())
        .filter(|(text, _)| seen.insert(text.clone()))
        .map(|(content, at)| MemoryItem {
            id: MemoryId::new(Uuid::now_v7().to_string()),
            kind: MemoryKind::Request,
            content,
            task: None,
            source_session: Some(session.clone()),
            created_at_ms: at,
        })
        .collect()
}

/// `request` without the words that are Jarvis's name: a request woken by it
/// carries it (ADR-0197), and it would recall every item that does.
fn without_the_name(request: &str) -> String {
    let kept: Vec<&str> = request
        .split_whitespace()
        .filter(|token| {
            let said = words(token);
            said.is_empty() || !said.iter().all(|word| is_spoken_name(word))
        })
        .collect();
    kept.join(" ")
}

fn rejected(error: CommandError) -> CommandOutcome {
    CommandOutcome::Rejected { error }
}

fn unknown(id: MemoryId) -> CommandOutcome {
    rejected(CommandError::UnknownMemoryItem { id })
}

/// The memory failed: logged, and refused without the reason.
fn unavailable(err: &StoreError) -> CommandOutcome {
    tracing::error!(error = %err, "cannot read or change the memory");
    CommandOutcome::Rejected {
        error: CommandError::MemoryUnavailable,
    }
}

#[cfg(test)]
mod tests;
