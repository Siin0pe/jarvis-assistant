//! What one language's reading rule provides: the separators, dates, times,
//! units and words a sentence is read with.

use super::pieces::{Number, Piece};
use super::units::Unit;

/// The fewest digits of a run that starts with 0 or « + » and is read as a
/// phone number or a reference, not as an amount.
pub(super) const PHONE_DIGITS: usize = 9;

/// A rule that reads the pieces from an index: what they read as, and the
/// index past them.
type Rule = fn(&[Piece], usize) -> Option<(String, usize)>;

/// [`Rule`] for a number already parsed.
type NumberRule = fn(&[Piece], usize, &Number) -> Option<(String, usize)>;

pub(super) struct Reading {
    pub(super) separators: fn(&[char]) -> Vec<char>,
    pub(super) date: Rule,
    pub(super) time: Rule,
    pub(super) ordinal_word: fn(u64, &str) -> Option<String>,
    pub(super) decade: Option<NumberRule>,
    pub(super) quantity: fn(&Number, Unit) -> String,
    pub(super) plain: fn(&[Piece], usize, &Number) -> String,
    pub(super) minus: &'static str,
    pub(super) number_word: &'static str,
    pub(super) roman_in_context: fn(&[Piece], usize, &str) -> Option<String>,
}
