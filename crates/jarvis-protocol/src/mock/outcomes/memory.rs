//! `memory.list`'s scripted answer: the mockup's « Écoute et mémoire » rows,
//! a page against a larger total.

use crate::command::CommandOutcome;
use crate::ids::MemoryId;
use crate::memory::{MemoryCursor, MemoryItem, MemoryKind};

/// `memory.list`: the first page of the memory, the mockup's rows, against
/// a total of 38. A next page follows, so the settings show their page's
/// count against the total.
#[must_use]
pub(super) fn memory_list() -> CommandOutcome {
    /// The mockup's rows, newest first, at noon UTC of November 2026.
    const ITEMS: [(&str, &str, u64); 5] = [
        (
            "mem-partiel",
            "Tu prépares le partiel de droit des contrats du 15 janvier",
            1_795_867_200_000,
        ),
        (
            "mem-mails",
            "Tes mails pro se terminent par « Bien cordialement »",
            1_795_694_400_000,
        ),
        (
            "mem-fiches",
            "Tu préfères les fiches de révision sur une page, avec un exemple par notion",
            1_795_521_600_000,
        ),
        (
            "mem-rapports",
            "Tes rapports sont rangés dans D:\\Travail\\Rapports",
            1_795_176_000_000,
        ),
        (
            "mem-reunion",
            "Réunion d'équipe chaque lundi à 10 h",
            1_795_003_200_000,
        ),
    ];
    let items: Vec<MemoryItem> = ITEMS
        .into_iter()
        .map(|(id, content, created_at_ms)| MemoryItem {
            id: MemoryId::new(id),
            kind: MemoryKind::Request,
            content: content.to_owned(),
            task: None,
            source_session: None,
            created_at_ms: crate::Timestamp::new(created_at_ms),
        })
        .collect();
    let next = items.last().map(MemoryCursor::after);
    CommandOutcome::Memory {
        items,
        total: 38,
        next,
    }
}

/// The two answers `memory.list` gives the demo in order: the first page,
/// then an empty last one, so « Afficher plus » stops instead of listing the
/// same rows again.
#[must_use]
pub(super) fn memory_list_sequence() -> Vec<CommandOutcome> {
    vec![
        memory_list(),
        CommandOutcome::Memory {
            items: Vec::new(),
            total: 38,
            next: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::{CommandOutcome, MemoryCursor};

    /// The memory's first page: the mockup's rows, a total larger than the
    /// page, and a cursor after its last item.
    #[test]
    fn the_memory_fixture_pages_against_a_total() {
        let CommandOutcome::Memory { items, total, next } = super::memory_list() else {
            panic!("memory.list answers a memory");
        };
        assert_eq!(items.len(), 5);
        assert_eq!(total, 38);
        assert_eq!(next, items.last().map(MemoryCursor::after));
    }

    /// The demo's second answer ends the list instead of repeating the page.
    #[test]
    fn the_memory_sequence_ends_after_its_first_page() {
        let answers = super::memory_list_sequence();
        let CommandOutcome::Memory { items, total, next } = &answers[1] else {
            panic!("memory.list answers a memory");
        };
        assert_eq!(items.as_slice(), []);
        assert_eq!(*total, 38);
        assert!(next.is_none());
    }
}
