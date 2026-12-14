use std::fs;

use jiff::civil::{Date, date};

use super::file::FILE_NAME;
use super::{Cards, DeckCount, MAX_DECKS, SIDE_MAX_CHARS};
use crate::error::StudyError;

const TODAY: Date = date(2026, 12, 14);

fn deck(name: &str, cards: usize, due: usize) -> DeckCount {
    DeckCount {
        name: name.to_owned(),
        cards,
        due,
    }
}

#[test]
fn a_new_card_is_due_the_day_it_is_added_in_a_deck_named_as_first_written() {
    let mut cards = Cards::default();
    let added = cards
        .add(
            "Histoire",
            "Date de la prise\nde la Bastille ?",
            " 1789 ",
            TODAY,
        )
        .unwrap();
    assert_eq!(added.id, 1);
    assert_eq!(added.front, "Date de la prise de la Bastille ?");
    assert_eq!(added.back, "1789");
    assert_eq!((added.level, added.due), (1, TODAY));
    let second = cards
        .add("  histoire ", "Sacre de Napoléon ?", "1804", TODAY)
        .unwrap();
    assert_eq!((second.id, second.deck.as_str()), (2, "Histoire"));
    assert_eq!(cards.decks(TODAY), [deck("Histoire", 2, 2)]);
}

#[test]
fn a_known_card_moves_up_a_box_and_a_forgotten_one_starts_again_tomorrow() {
    let mut cards = Cards::default();
    cards
        .add("Chimie", "Symbole du sodium ?", "Na", TODAY)
        .unwrap();
    let days: Vec<(u8, Date)> = (0..6)
        .map(|_| {
            let card = cards.review(1, true, TODAY).unwrap();
            (card.level, card.due)
        })
        .collect();
    assert_eq!(
        days,
        [
            (2, date(2026, 12, 16)),
            (3, date(2026, 12, 18)),
            (4, date(2026, 12, 21)),
            (5, date(2026, 12, 28)),
            (5, date(2026, 12, 28)),
            (5, date(2026, 12, 28)),
        ]
    );
    let forgotten = cards.review(1, false, TODAY).unwrap();
    assert_eq!((forgotten.level, forgotten.due), (1, date(2026, 12, 15)));
    assert!(cards.review(9, true, TODAY).is_err());
}

#[test]
fn the_cards_due_are_today_s_and_the_late_ones_oldest_first_by_deck() {
    let mut cards = Cards::default();
    cards
        .add("Chimie", "Na ?", "Sodium", date(2026, 12, 13))
        .unwrap();
    cards
        .add("Histoire", "1789 ?", "Révolution", TODAY)
        .unwrap();
    cards
        .add("Chimie", "K ?", "Potassium", date(2026, 12, 10))
        .unwrap();
    cards
        .add("Chimie", "Fe ?", "Fer", date(2026, 12, 15))
        .unwrap();
    let ids = |deck: Option<&str>| -> Vec<u32> {
        cards
            .due(TODAY, deck)
            .unwrap()
            .iter()
            .map(|card| card.id)
            .collect()
    };
    assert_eq!(ids(None), [3, 1, 2]);
    assert_eq!(ids(Some("chimie")), [3, 1]);
    assert_eq!(
        cards.decks(TODAY),
        [deck("Chimie", 3, 2), deck("Histoire", 1, 1)]
    );
    let unknown = cards.due(TODAY, Some("Maths")).unwrap_err().to_string();
    assert!(unknown.contains("the decks: Chimie, Histoire"), "{unknown}");
}

#[test]
fn the_texts_list_each_deck_and_each_card_on_lines_of_their_own() {
    let mut cards = Cards::default();
    assert_eq!(cards.due_text(TODAY, None).unwrap(), "No card due today.");
    assert!(cards.decks_text(TODAY).starts_with("No deck yet"));
    cards
        .add("Histoire", "1789 ?", "La Révolution", TODAY)
        .unwrap();
    cards
        .add("Histoire", "1804 ?", "Le Sacre", date(2026, 12, 20))
        .unwrap();
    assert_eq!(
        cards.decks_text(TODAY),
        "Decks:\n- « Histoire »: 2 cards, 1 due today"
    );
    assert_eq!(
        cards.due_text(TODAY, None).unwrap(),
        "Cards due today: 1\n- card 1 in « Histoire »\n  Q: 1789 ?\n  A: La Révolution"
    );
}

#[test]
fn a_text_empty_or_too_long_and_a_deck_past_the_bound_are_refused() {
    let mut cards = Cards::default();
    assert!(cards.add("Histoire", "  ", "1789", TODAY).is_err());
    let long = "a".repeat(SIDE_MAX_CHARS + 1);
    assert!(cards.add("Histoire", "Q", &long, TODAY).is_err());
    for n in 0..MAX_DECKS {
        cards.add(&format!("Paquet {n}"), "Q", "R", TODAY).unwrap();
    }
    let full = cards.add("Encore", "Q", "R", TODAY).unwrap_err();
    assert!(matches!(full, StudyError::Invalid(_)), "{full:?}");
    cards.add("paquet 3", "Q2", "R2", TODAY).unwrap();
}

#[test]
fn the_record_round_trips_with_each_card_s_number_box_and_date() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(Cards::load(folder.path()).unwrap(), Cards::default());
    let mut cards = Cards::default();
    cards.add("Chimie", "Na ?", "Sodium", TODAY).unwrap();
    cards.add("Chimie", "K ?", "Potassium", TODAY).unwrap();
    cards.review(2, true, TODAY).unwrap();
    cards.save(folder.path()).unwrap();
    assert_eq!(Cards::load(folder.path()).unwrap(), cards);
}

#[test]
fn a_stored_card_the_plugin_would_refuse_makes_the_file_unreadable() {
    let folder = tempfile::tempdir().unwrap();
    let write = |cards: String| {
        fs::write(
            folder.path().join(FILE_NAME),
            format!(r#"{{"version": 1, "cards": [{cards}]}}"#),
        )
        .unwrap();
    };
    let card = |id: u32, level: u8, due: &str, front: &str| {
        format!(
            r#"{{"id": {id}, "deck": "D", "front": "{front}", "back": "B", "level": {level}, "due": "{due}"}}"#
        )
    };
    let refused = |what: &str| {
        let error = Cards::load(folder.path()).unwrap_err();
        assert!(
            matches!(error, StudyError::Stored { .. }),
            "{what}: {error:?}"
        );
    };
    write(card(1, 6, "2026-12-14", "Q"));
    refused("a box past the last");
    write(card(1, 1, "14/12/2026", "Q"));
    refused("a date of another shape");
    write(format!(
        "{}, {}",
        card(4, 1, "2026-12-14", "Q"),
        card(4, 2, "2026-12-14", "R")
    ));
    refused("a number held twice");
    write(card(1, 1, "2026-12-14", " "));
    refused("an empty question");
    fs::write(
        folder.path().join(FILE_NAME),
        r#"{"version": 9, "cards": []}"#,
    )
    .unwrap();
    refused("another version");
    write(card(7, 3, "2026-12-20", "Q"));
    let kept = Cards::load(folder.path()).unwrap();
    assert_eq!(
        (kept.cards[0].id, kept.cards[0].level, kept.cards[0].due),
        (7, 3, date(2026, 12, 20))
    );
}
