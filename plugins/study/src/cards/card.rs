//! One revision card: a leaf the deck and its file import.

use jiff::civil::Date;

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
