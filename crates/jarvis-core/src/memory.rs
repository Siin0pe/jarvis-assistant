//! [`Memory`]: Jarvis's long-term local memory (EF-29, spec §6.2's
//! `MemoryStore`). It keeps what the model remembers during a turn
//! (`memory.remember`, ADR-0057), recalls the newest preferences and
//! procedures for each turn (`AgentLoop --> MemoryStore : rappel du
//! contexte`), and lists, corrects and erases them for the settings
//! (`memory.list`, `memory.update`, `memory.forget`, `memory.clear`).
//!
//! The items live behind the [`MemoryStore`] port, which `jarvis-storage`
//! implements: the core holds no SQL (ADR-0012, ADR-0015).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use jarvis_protocol::{
    CommandError, CommandOutcome, Lang, MemoryCursor, MemoryId, MemoryItem, MemoryKind,
    MemoryRewrite, MemoryStore, PageSize, StoreError, Timestamp,
};
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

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
            generation: AtomicU64::new(0),
            changing: AsyncMutex::new(()),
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

    /// The user's preferences and procedures, newest first, at most four
    /// (`RECALL_K`); none when the memory is off or cannot be read (logged):
    /// a turn never fails for its memory.
    pub async fn recall(&self) -> Vec<MemoryItem> {
        if !self.is_enabled() {
            return Vec::new();
        }
        let store = Arc::clone(&self.store);
        read(move || store.recall(RECALL_K))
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
    /// procedure with the exact same task name in place.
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

    /// One page of the items, newest first (`memory.list`).
    pub async fn list(&self, after: Option<MemoryCursor>, limit: PageSize) -> CommandOutcome {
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
    /// limits of a new one. A refusal is worded in `lang`, the setting's.
    pub async fn update(&self, id: MemoryId, content: String, lang: Lang) -> CommandOutcome {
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
        let store = Arc::clone(&self.store);
        let asked = id.clone();
        let write = move || store.update(&asked, &content);
        match blocking(write, StoreError::Write).await {
            Ok(MemoryRewrite::Done) => CommandOutcome::Accepted,
            Ok(MemoryRewrite::Unknown) => unknown(id),
            Ok(MemoryRewrite::Duplicate) => rejected(CommandError::MemoryItemExists),
            Err(err) => unavailable(&err),
        }
    }

    /// Erases the item `id` (`memory.forget`).
    pub async fn forget(&self, id: MemoryId) -> CommandOutcome {
        let _changing = self.changing.lock().await;
        let store = Arc::clone(&self.store);
        let asked = id.clone();
        match blocking(move || store.forget(&asked), StoreError::Write).await {
            Ok(true) => CommandOutcome::Accepted,
            Ok(false) => unknown(id),
            Err(err) => unavailable(&err),
        }
    }

    /// Erases every item (`memory.clear`), those still on their way
    /// included: nothing asked before the command comes back after it.
    pub async fn clear(&self) -> CommandOutcome {
        let _changing = self.changing.lock().await;
        let store = Arc::clone(&self.store);
        match read(move || store.clear()).await {
            Ok(()) => {
                // The store is erased: every write asked under an older
                // generation is dropped rather than landing after it.
                self.generation.fetch_add(1, Ordering::SeqCst);
                CommandOutcome::Accepted
            }
            Err(err) => unavailable(&err),
        }
    }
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
