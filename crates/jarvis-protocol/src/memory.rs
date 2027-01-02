//! Long-term local memory (EF-29): the items Jarvis keeps from one
//! conversation to the next, how `memory.list` pages them, and the
//! [`MemoryStore`] port that keeps them.

use crate::units::Timestamp;
use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::history::PageSize;
use crate::ids::{MemoryId, SessionId};
use crate::traits::StoreError;

/// Longest memory item, in bytes of UTF-8: a longer text is not kept.
/// Counted in bytes, not characters, so the recalled items' share of the
/// system prompt is bounded whatever the script (2,500 tokens).
///
/// 400 bytes are about 380 characters of French.
pub const MEMORY_ITEM_MAX_BYTES: usize = 400;

/// What a memory item records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName)]
#[serde(rename_all = "snake_case")]
// Its name as serialized, read from the serde attributes.
#[wire_name(get = "as_str", from = "from_name")]
#[ts(export)]
pub enum MemoryKind {
    /// A preference of the user.
    Preference,
    /// A past request kept by an earlier version: listed and erasable, never
    /// added.
    Request,
    /// A procedure the user taught for a named task.
    Procedure,
}

/// One remembered item, shown and erasable in the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MemoryItem {
    /// Identifier.
    pub id: MemoryId,
    /// What it records.
    pub kind: MemoryKind,
    /// The content, in plain text.
    pub content: String,
    /// The short name of the task a procedure answers; absent for other kinds.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<String>,
    /// The session it was extracted from; `None` once that session is gone
    /// from the history.
    pub source_session: Option<SessionId>,
    /// When it was last remembered, in milliseconds since the Unix epoch
    /// (« Retenu le … »).
    pub created_at_ms: Timestamp,
}

/// Where the next page of `memory.list` starts: the last item of the
/// previous page.
///
/// Items are listed newest first, then by identifier: the pair is unique,
/// so two items remembered at the same millisecond on each side of a page
/// boundary are both listed, once each.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct MemoryCursor {
    /// That item's [`MemoryItem::created_at_ms`].
    pub created_at_ms: Timestamp,
    /// That item.
    pub id: MemoryId,
}

impl MemoryCursor {
    /// The cursor that continues after `item`.
    #[must_use]
    pub fn after(item: &MemoryItem) -> Self {
        Self {
            created_at_ms: item.created_at_ms,
            // A copy: the cursor outlives the page.
            id: item.id.clone(),
        }
    }
}

/// One page of the memory, newest first (`memory.list`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryPage {
    /// The items of this page.
    pub items: Vec<MemoryItem>,
    /// How many items the memory holds in all (« 5 souvenirs affichés sur
    /// 38 »).
    pub total: u32,
    /// Where the next page starts; `None` on the last page.
    pub next: Option<MemoryCursor>,
}

/// What [`MemoryStore::update`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryRewrite {
    /// The item has the new text.
    Done,
    /// There is no such item.
    Unknown,
    /// Another item already has this text: nothing changed.
    Duplicate,
}

/// Keeps the memory items (EF-29): the core's `Memory` remembers a
/// preference or procedure through it, recalls the newest ones for a turn,
/// and lists, corrects and erases the items for the settings. Implemented by
/// `jarvis-storage`.
///
/// Blocking SQLite I/O: an async caller runs it on a blocking thread.
pub trait MemoryStore: Send + Sync {
    /// Keeps `items`. A request or preference whose content equals one already
    /// kept is not added twice: the kept one takes the new item's date and
    /// session. A procedure is deduplicated by its task instead: one procedure
    /// per task, replaced in place when taught again.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn remember(&self, items: &[MemoryItem]) -> Result<(), StoreError>;

    /// At most `k` items: the preferences and procedures, newest first;
    /// requests are never recalled.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn recall(&self, k: usize) -> Result<Vec<MemoryItem>, StoreError>;

    /// One page of the items, newest first, starting after `after`.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn list(&self, after: Option<&MemoryCursor>, limit: PageSize)
    -> Result<MemoryPage, StoreError>;

    /// The item `id`; `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn item(&self, id: &MemoryId) -> Result<Option<MemoryItem>, StoreError>;

    /// Gives the item `id` the text `content`, keeping its kind, task, date
    /// and source, so that it is recalled by the words of the new text only.
    /// Two non-procedure items never have the same text; two procedures for
    /// different tasks may share their steps.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn update(&self, id: &MemoryId, content: &str) -> Result<MemoryRewrite, StoreError>;

    /// Erases the item `id`; `false` when there is none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn forget(&self, id: &MemoryId) -> Result<bool, StoreError>;

    /// Erases every item.
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the database cannot be written.
    fn clear(&self) -> Result<(), StoreError>;
}

#[cfg(test)]
mod tests {
    use super::{MemoryCursor, MemoryId, MemoryItem, MemoryKind};

    #[test]
    fn a_memory_kind_name_is_what_serde_writes_and_reads_back() {
        for kind in [
            MemoryKind::Preference,
            MemoryKind::Request,
            MemoryKind::Procedure,
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.as_str());
            assert_eq!(MemoryKind::from_name(kind.as_str()), Some(kind));
        }
        assert_eq!(MemoryKind::from_name("Preference"), None);
    }

    #[test]
    fn a_memory_cursor_continues_after_its_item() {
        let item = MemoryItem {
            id: MemoryId::new("m1"),
            kind: MemoryKind::Request,
            content: "mets la musique".into(),
            task: None,
            source_session: None,
            created_at_ms: crate::Timestamp::new(7),
        };
        assert_eq!(
            MemoryCursor::after(&item),
            MemoryCursor {
                created_at_ms: crate::Timestamp::new(7),
                id: MemoryId::new("m1"),
            }
        );
    }
}
