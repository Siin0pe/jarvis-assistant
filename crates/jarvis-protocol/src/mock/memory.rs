//! [`MockMemoryStore`]: the memory in memory.

use parking_lot::Mutex;

use crate::history::PageSize;
use crate::ids::MemoryId;
use crate::memory::{MemoryCursor, MemoryItem, MemoryKind, MemoryPage, MemoryRewrite, MemoryStore};
use crate::traits::StoreError;

use super::refusal::Refusal;

/// A [`MemoryStore`] in memory: the items kept and how many recalls were
/// asked.
///
/// Its recall gives the newest preferences and procedures, as the real store
/// does: enough for the core's tests, which check what reaches the store and
/// the prompt.
#[derive(Debug, Default)]
pub struct MockMemoryStore {
    items: Mutex<Vec<MemoryItem>>,
    recalls: Mutex<u32>,
    refusal: Refusal,
}

impl MockMemoryStore {
    /// An empty memory.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Every item kept, in the order it was first kept.
    #[must_use]
    pub fn items(&self) -> Vec<MemoryItem> {
        self.items.lock().clone()
    }

    /// How many recalls were asked.
    #[must_use]
    pub fn recalls(&self) -> u32 {
        *self.recalls.lock()
    }

    /// Makes every call fail (disk full, database locked).
    pub fn fail(&self, fail: bool) {
        self.refusal.set(fail);
    }
}

impl MemoryStore for MockMemoryStore {
    fn remember(&self, items: &[MemoryItem]) -> Result<(), StoreError> {
        self.refusal.check(StoreError::Write)?;
        let mut kept = self.items.lock();
        for item in items {
            if item.kind == MemoryKind::Procedure {
                match kept.iter_mut().find(|old| {
                    old.kind == MemoryKind::Procedure && old.task.is_some() && old.task == item.task
                }) {
                    Some(old) => {
                        old.task.clone_from(&item.task);
                        old.content.clone_from(&item.content);
                        old.created_at_ms = item.created_at_ms;
                        old.source_session.clone_from(&item.source_session);
                    }
                    None => kept.push(item.clone()),
                }
                continue;
            }
            match kept
                .iter_mut()
                .find(|old| old.kind != MemoryKind::Procedure && old.content == item.content)
            {
                Some(old) => {
                    old.created_at_ms = item.created_at_ms;
                    old.source_session.clone_from(&item.source_session);
                    if item.kind == MemoryKind::Preference {
                        old.kind = item.kind;
                    }
                }
                None => kept.push(item.clone()),
            }
        }
        Ok(())
    }

    fn recall(&self, k: usize) -> Result<Vec<MemoryItem>, StoreError> {
        self.refusal.check(StoreError::Read)?;
        *self.recalls.lock() += 1;
        if k == 0 {
            return Ok(Vec::new());
        }
        let mut items: Vec<MemoryItem> = self
            .items
            .lock()
            .iter()
            .filter(|item| item.kind != MemoryKind::Request)
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        items.truncate(k);
        Ok(items)
    }

    fn list(
        &self,
        after: Option<&MemoryCursor>,
        limit: PageSize,
    ) -> Result<MemoryPage, StoreError> {
        self.refusal.check(StoreError::Read)?;
        let mut items = self.items.lock().clone();
        items.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
        if let Some(after) = after {
            items.retain(|item| {
                item.created_at_ms < after.created_at_ms
                    || (item.created_at_ms == after.created_at_ms && item.id > after.id)
            });
        }
        let limit = limit.get() as usize;
        let more = items.len() > limit;
        items.truncate(limit);
        let next = items.last().filter(|_| more).map(MemoryCursor::after);
        Ok(MemoryPage { items, total, next })
    }

    fn item(&self, id: &MemoryId) -> Result<Option<MemoryItem>, StoreError> {
        self.refusal.check(StoreError::Read)?;
        Ok(self
            .items
            .lock()
            .iter()
            .find(|item| &item.id == id)
            .cloned())
    }

    fn update(&self, id: &MemoryId, content: &str) -> Result<MemoryRewrite, StoreError> {
        self.refusal.check(StoreError::Write)?;
        let mut kept = self.items.lock();
        let Some(at) = kept.iter().position(|item| &item.id == id) else {
            return Ok(MemoryRewrite::Unknown);
        };
        let target = &kept[at];
        let duplicate = if target.kind == MemoryKind::Procedure {
            kept.iter().any(|item| {
                item.kind == MemoryKind::Procedure
                    && item.task.is_some()
                    && item.task == target.task
                    && &item.id != id
            })
        } else {
            kept.iter().any(|item| {
                item.kind != MemoryKind::Procedure && item.content == content && &item.id != id
            })
        };
        if duplicate {
            return Ok(MemoryRewrite::Duplicate);
        }
        content.clone_into(&mut kept[at].content);
        Ok(MemoryRewrite::Done)
    }

    fn forget(&self, id: &MemoryId) -> Result<bool, StoreError> {
        self.refusal.check(StoreError::Write)?;
        let mut kept = self.items.lock();
        let before = kept.len();
        kept.retain(|item| &item.id != id);
        Ok(kept.len() < before)
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.refusal.check(StoreError::Write)?;
        self.items.lock().clear();
        Ok(())
    }
}
