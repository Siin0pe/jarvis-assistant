//! The revision cards: a question on one side, its answer on the other, kept
//! in decks and reviewed on the Leitner system. A new card is due the day it
//! is added; a card the user knew moves up a box and comes back later, one
//! the user did not know goes back to the first box and comes back the next
//! day. The record is `cards.json` (`cards/file.rs`).

use std::fmt::Write as _;

use jiff::ToSpan as _;
use jiff::civil::Date;

use crate::error::StudyError;

mod file;

/// The most cards kept: 2,000, proposed (a round bound, not measured).
pub const MAX_CARDS: usize = 2_000;

/// The most decks: 50, proposed (a round bound, not measured).
pub const MAX_DECKS: usize = 50;

/// The longest deck name, in characters: 80, as a mail template's name.
pub const DECK_MAX_CHARS: usize = 80;

/// The longest side of a card, in characters: 500, proposed.
pub const SIDE_MAX_CHARS: usize = 500;

/// The most cards one `study.cards_due` lists: 50, proposed, so a long
/// backlog stays a short result.
pub const MAX_DUE_LISTED: usize = 50;

/// The days before a card of each box comes back, box 1 first: 1, 2, 4, 7
/// and 14 days, the five boxes of the Leitner system as `SaveMyExams` sets
/// them (proposed).
pub const INTERVAL_DAYS: [i64; 5] = [1, 2, 4, 7, 14];

/// The highest box.
const LAST_BOX: u8 = 5;

/// One card of a deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    /// Its number, the one the model and the window name it by.
    pub(crate) id: u32,
    /// The deck it belongs to.
    pub(crate) deck: String,
    /// The question.
    pub(crate) front: String,
    /// The answer.
    pub(crate) back: String,
    /// Its Leitner box, from 1 to 5.
    pub(crate) level: u8,
    /// The local date it is next due.
    pub(crate) due: Date,
}

/// A deck as `study.decks` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeckCount {
    /// Its name.
    pub(crate) name: String,
    /// Its cards.
    pub(crate) cards: usize,
    /// Its cards due today or earlier.
    pub(crate) due: usize,
}

/// Every card of the user, in the order they were added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Cards {
    pub(crate) cards: Vec<Card>,
}

impl Cards {
    /// Adds a card to `deck`, which it starts when no deck has that name;
    /// the card is due `today`.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when a text is empty or too long, or the
    /// cards or the decks are full.
    pub(crate) fn add(
        &mut self,
        deck: &str,
        front: &str,
        back: &str,
        today: Date,
    ) -> Result<&Card, StudyError> {
        let deck = one_line(deck, "the deck's name", DECK_MAX_CHARS)?;
        let front = one_line(front, "the question", SIDE_MAX_CHARS)?;
        let back = one_line(back, "the answer", SIDE_MAX_CHARS)?;
        if self.cards.len() >= MAX_CARDS {
            return Err(StudyError::Invalid(format!(
                "{MAX_CARDS} cards are kept at most"
            )));
        }
        let deck = match self.deck_named(&deck) {
            Some(known) => known.to_owned(),
            None if self.decks_count() >= MAX_DECKS => {
                return Err(StudyError::Invalid(format!(
                    "{MAX_DECKS} decks are kept at most: add the card to a deck there is"
                )));
            }
            None => deck,
        };
        let id = self.cards.iter().map(|card| card.id).max().unwrap_or(0) + 1;
        self.cards.push(Card {
            id,
            deck,
            front,
            back,
            level: 1,
            due: today,
        });
        Ok(&self.cards[self.cards.len() - 1])
    }

    /// Counts one review of card `id`: known, it moves up a box; not known,
    /// it goes back to the first. Either way it is due again after its box's
    /// days.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no card has that number.
    pub(crate) fn review(
        &mut self,
        id: u32,
        known: bool,
        today: Date,
    ) -> Result<&Card, StudyError> {
        let card = self
            .cards
            .iter_mut()
            .find(|card| card.id == id)
            .ok_or_else(|| StudyError::Invalid(format!("no card has the number {id}")))?;
        card.level = if known {
            (card.level + 1).min(LAST_BOX)
        } else {
            1
        };
        card.due = after(today, card.level)?;
        Ok(card)
    }

    /// The decks, in the order their first card was added, with their cards
    /// and the cards due on `today`.
    pub(crate) fn decks(&self, today: Date) -> Vec<DeckCount> {
        let mut decks: Vec<DeckCount> = Vec::new();
        for card in &self.cards {
            let index = match decks.iter().position(|deck| deck.name == card.deck) {
                Some(index) => index,
                None => {
                    decks.push(DeckCount {
                        name: card.deck.clone(),
                        cards: 0,
                        due: 0,
                    });
                    decks.len() - 1
                }
            };
            decks[index].cards += 1;
            if card.due <= today {
                decks[index].due += 1;
            }
        }
        decks
    }

    /// The cards due on `today`, of one deck or of all, the longest waiting
    /// first.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when no deck has the name, with the names
    /// there are.
    pub(crate) fn due(&self, today: Date, deck: Option<&str>) -> Result<Vec<&Card>, StudyError> {
        let deck = match deck {
            Some(name) => Some(self.deck_named(name).ok_or_else(|| self.unknown(name))?),
            None => None,
        };
        let mut due: Vec<&Card> = self
            .cards
            .iter()
            .filter(|card| card.due <= today && deck.is_none_or(|deck| card.deck == deck))
            .collect();
        due.sort_by_key(|card| (card.due, card.id));
        Ok(due)
    }

    /// The decks as the model and the window read them.
    pub(crate) fn decks_text(&self, today: Date) -> String {
        let decks = self.decks(today);
        if decks.is_empty() {
            return "No deck yet: study.add_card starts one with its first card.".to_owned();
        }
        let mut text = String::from("Decks:");
        for deck in decks {
            let cards = if deck.cards == 1 { "card" } else { "cards" };
            // Writing to a `String` cannot fail.
            write!(
                text,
                "\n- « {} »: {} {cards}, {} due today",
                deck.name, deck.cards, deck.due
            )
            .ok();
        }
        text
    }

    /// The cards due on `today` as the model and the window read them: each
    /// card's number and deck, then its question and its answer on a line of
    /// their own.
    ///
    /// # Errors
    ///
    /// The errors of [`due`](Self::due).
    pub(crate) fn due_text(&self, today: Date, deck: Option<&str>) -> Result<String, StudyError> {
        let due = self.due(today, deck)?;
        if due.is_empty() {
            return Ok("No card due today.".to_owned());
        }
        let mut text = if due.len() > MAX_DUE_LISTED {
            format!(
                "Cards due today: {} (the first {MAX_DUE_LISTED} listed)",
                due.len()
            )
        } else {
            format!("Cards due today: {}", due.len())
        };
        for card in due.iter().take(MAX_DUE_LISTED) {
            write!(
                text,
                "\n- card {} in « {} »\n  Q: {}\n  A: {}",
                card.id, card.deck, card.front, card.back
            )
            .ok();
        }
        Ok(text)
    }

    /// The name of the deck `name` calls, written as its first card has it.
    fn deck_named(&self, name: &str) -> Option<&str> {
        let wanted = name.split_whitespace().collect::<Vec<_>>().join(" ");
        self.cards
            .iter()
            .find(|card| card.deck.to_lowercase() == wanted.to_lowercase())
            .map(|card| card.deck.as_str())
    }

    /// How many decks there are.
    fn decks_count(&self) -> usize {
        let mut names: Vec<&str> = self.cards.iter().map(|card| card.deck.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    fn unknown(&self, name: &str) -> StudyError {
        let names: Vec<String> = self
            .decks(Date::MIN)
            .into_iter()
            .map(|deck| deck.name)
            .collect();
        if names.is_empty() {
            return StudyError::Invalid(format!(
                "no deck is named « {} »: the user has no deck yet",
                name.trim()
            ));
        }
        StudyError::Invalid(format!(
            "no deck is named « {} »; the decks: {}",
            name.trim(),
            names.join(", ")
        ))
    }
}

/// `text` on one line, its runs of spaces and line breaks made one space.
///
/// # Errors
///
/// [`StudyError::Invalid`] when it is empty or longer than `max` characters.
fn one_line(text: &str, what: &str, max: usize) -> Result<String, StudyError> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return Err(StudyError::Invalid(format!("{what} is empty")));
    }
    if line.chars().count() > max {
        return Err(StudyError::Invalid(format!(
            "{what} is longer than {max} characters"
        )));
    }
    Ok(line)
}

/// The date a card of box `level` reviewed on `today` is due again.
fn after(today: Date, level: u8) -> Result<Date, StudyError> {
    let days = INTERVAL_DAYS[usize::from(level.clamp(1, LAST_BOX)) - 1];
    today.checked_add(days.days()).map_err(|error| {
        StudyError::Invalid(format!("the next review is past the calendar: {error}"))
    })
}

#[cfg(test)]
mod tests;
