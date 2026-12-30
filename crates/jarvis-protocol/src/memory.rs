//! Long-term local memory (EF-29): the items Jarvis keeps from one
//! conversation to the next, how `memory.list` pages them, and the
//! [`MemoryStore`] port that keeps them.

use crate::units::Timestamp;
use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::history::PageSize;
use crate::ids::{MemoryId, SessionId};
use crate::traits::StoreError;

/// Longest memory item, in bytes of UTF-8: a longer request is not kept.
/// Counted in bytes, not characters, so the recalled items' share of the
/// system prompt is bounded whatever the script (2,500 tokens).
///
/// The call rule's longest request when « Jarvis » opens the sentence
/// (400 characters), about 380 characters of French; a
/// longer typed text (a pasted document) is not a request to recall.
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
    /// A past request worth recalling.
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

/// Keeps the memory items (EF-29): the core's `Memory` remembers a closed
/// session's requests through it, recalls the most relevant ones for a
/// turn, and lists, corrects and erases them for the settings. Implemented by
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

    /// At most `k` items: the procedures whose task words all appear in
    /// `query` (plural and accents folded), then the preferences, which hold
    /// whatever is asked, then the requests sharing words with `query`, the
    /// most relevant first in each kind.
    ///
    /// # Errors
    ///
    /// [`StoreError::Read`] when the database cannot be read, or holds a
    /// value Jarvis cannot read.
    fn recall(&self, query: &str, k: usize) -> Result<Vec<MemoryItem>, StoreError>;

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

/// Whether every word of `task` is in `request`, ignoring case and accents
/// and accepting a plural for its singular.
#[must_use]
pub fn task_words_match(task: &str, request: &str) -> bool {
    let wanted = words(task);
    if wanted.is_empty() {
        return false;
    }
    let asked = words(request);
    wanted
        .iter()
        .all(|word| asked.iter().any(|candidate| same_word(word, candidate)))
}

/// Whether two procedure tasks name the same task, ignoring case, accents
/// and a plural `s` or `x`.
#[must_use]
pub fn same_task(a: &str, b: &str) -> bool {
    let first = words(a);
    let second = words(b);
    !first.is_empty()
        && first.len() == second.len()
        && first
            .iter()
            .zip(&second)
            .all(|(left, right)| same_word(left, right))
}

/// The words of `text`, without accents and lowercase.
fn words(text: &str) -> Vec<String> {
    let folded: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether two folded words are one word or its plural.
fn same_word(a: &str, b: &str) -> bool {
    stem(a) == stem(b)
}

/// `word` without a final French or English plural `s` or `x`.
fn stem(word: &str) -> &str {
    if word.chars().count() > 2 && word.ends_with(['s', 'x']) {
        &word[..word.len() - 1]
    } else {
        word
    }
}

#[cfg(test)]
mod tests {
    use super::{MemoryCursor, MemoryId, MemoryItem, MemoryKind, same_task, task_words_match};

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
    fn a_task_matches_when_every_word_is_in_the_request_plural_and_accents_included() {
        assert!(task_words_match(
            "fiche de révision",
            "Fais-moi des fiches de revision"
        ));
        assert!(task_words_match("résumé", "fais un resumes"));
        assert!(task_words_match("fiches", "une fiche"));
        assert!(task_words_match("plan", "mon plan de revision"));
        assert!(!task_words_match("fiche de révision", "fais une fiche"));
        assert!(!task_words_match("fiche de révision", "révise"));
        assert!(!task_words_match("", "n'importe quoi"));
        assert!(!task_words_match("fiche", "?"));
    }

    #[test]
    fn same_task_ignores_case_accents_and_plurals() {
        assert!(same_task("Fiche de révision", "fiches de revision"));
        assert!(same_task("résumé", "resumes"));
        assert!(!same_task("fiche", "fiche de révision"));
        assert!(!same_task("fiche", "résumé"));
        assert!(!same_task("", ""));
        assert!(!same_task("???", "???"));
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
