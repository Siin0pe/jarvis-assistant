//! [`MockMemoryStore`]: the memory in memory.

use parking_lot::Mutex;

use crate::history::PageSize;
use crate::ids::MemoryId;
use crate::memory::{MemoryCursor, MemoryItem, MemoryKind, MemoryPage, MemoryStore};
use crate::traits::StoreError;

/// A [`MemoryStore`] in memory: the items kept, and the queries recalled.
///
/// Its recall keeps the items sharing a word with the query (ignoring
/// case), in the order they were kept: enough for the core's tests, which
/// check what reaches the store and the prompt, not the ranking (that is
/// `jarvis-storage`'s).
#[derive(Debug, Default)]
pub struct MockMemoryStore {
    items: Mutex<Vec<MemoryItem>>,
    recalls: Mutex<Vec<String>>,
    fail: Mutex<bool>,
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

    /// The queries recalled, in order.
    #[must_use]
    pub fn recalls(&self) -> Vec<String> {
        self.recalls.lock().clone()
    }

    /// Makes every call fail (disk full, database locked).
    pub fn fail(&self, fail: bool) {
        *self.fail.lock() = fail;
    }

    fn check(&self, error: fn(String) -> StoreError) -> Result<(), StoreError> {
        if *self.fail.lock() {
            Err(error("the mock refuses".to_owned()))
        } else {
            Ok(())
        }
    }
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

impl MemoryStore for MockMemoryStore {
    fn remember(&self, items: &[MemoryItem]) -> Result<(), StoreError> {
        self.check(StoreError::Write)?;
        let mut kept = self.items.lock();
        for item in items {
            match kept.iter_mut().find(|old| old.content == item.content) {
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

    fn recall(&self, query: &str, k: usize) -> Result<Vec<MemoryItem>, StoreError> {
        self.check(StoreError::Read)?;
        self.recalls.lock().push(query.to_owned());
        let asked = words(query);
        Ok(self
            .items
            .lock()
            .iter()
            .filter(|item| words(&item.content).iter().any(|word| asked.contains(word)))
            .take(k)
            .cloned()
            .collect())
    }

    fn list(
        &self,
        after: Option<&MemoryCursor>,
        limit: PageSize,
    ) -> Result<MemoryPage, StoreError> {
        self.check(StoreError::Read)?;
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

    fn forget(&self, id: &MemoryId) -> Result<bool, StoreError> {
        self.check(StoreError::Write)?;
        let mut kept = self.items.lock();
        let before = kept.len();
        kept.retain(|item| &item.id != id);
        Ok(kept.len() < before)
    }

    fn clear(&self) -> Result<(), StoreError> {
        self.check(StoreError::Write)?;
        self.items.lock().clear();
        Ok(())
    }
}
