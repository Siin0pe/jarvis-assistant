//! [`MockMemoryStore`]: the memory in memory.

use parking_lot::Mutex;

use crate::history::PageSize;
use crate::ids::MemoryId;
use crate::memory::{
    MemoryCursor, MemoryItem, MemoryKind, MemoryPage, MemoryRewrite, MemoryStore, same_task,
    task_words_match,
};
use crate::spoken_name::is_spoken_name;
use crate::traits::StoreError;

use super::refusal::Refusal;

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

    /// The queries recalled, in order.
    #[must_use]
    pub fn recalls(&self) -> Vec<String> {
        self.recalls.lock().clone()
    }

    /// Makes every call fail (disk full, database locked).
    pub fn fail(&self, fail: bool) {
        self.refusal.set(fail);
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
        self.refusal.check(StoreError::Write)?;
        let mut kept = self.items.lock();
        for item in items {
            if item.kind == MemoryKind::Procedure {
                match kept.iter_mut().find(|old| {
                    old.kind == MemoryKind::Procedure
                        && old
                            .task
                            .as_deref()
                            .zip(item.task.as_deref())
                            .is_some_and(|(a, b)| same_task(a, b))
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

    fn recall(&self, query: &str, k: usize) -> Result<Vec<MemoryItem>, StoreError> {
        self.refusal.check(StoreError::Read)?;
        self.recalls.lock().push(query.to_owned());
        let items = self.items.lock().clone();
        let mut procedures: Vec<MemoryItem> = items
            .iter()
            .filter(|item| {
                item.kind == MemoryKind::Procedure
                    && item
                        .task
                        .as_deref()
                        .is_some_and(|task| task_words_match(task, query))
            })
            .cloned()
            .collect();
        procedures.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut asked = words(query);
        asked.retain(|word| !is_spoken_name(word));
        let shares = |item: &MemoryItem| words(&item.content).iter().any(|w| asked.contains(w));
        let mut others: Vec<MemoryItem> = items
            .iter()
            .filter(|item| {
                item.kind != MemoryKind::Procedure
                    && (item.kind == MemoryKind::Preference || shares(item))
            })
            .cloned()
            .collect();
        others.sort_by_key(|item| (item.kind != MemoryKind::Preference, !shares(item)));
        procedures.extend(others);
        procedures.truncate(k);
        Ok(procedures)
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
                    && item
                        .task
                        .as_deref()
                        .zip(target.task.as_deref())
                        .is_some_and(|(a, b)| same_task(a, b))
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
