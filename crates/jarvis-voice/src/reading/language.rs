//! What one language's reading rule provides: the separators, dates, times,
//! units and words a sentence is read with.

use super::pieces::{Number, Piece};
use super::units::Unit;

/// The fewest digits of a run that starts with 0 or « + » and is read as a
/// phone number or a reference, not as an amount.
pub(super) const PHONE_DIGITS: usize = 9;

pub(super) struct Reading {
    pub(super) separators: fn(&[char]) -> Vec<char>,
    pub(super) date: fn(&[Piece], usize) -> Option<(String, usize)>,
    pub(super) time: fn(&[Piece], usize) -> Option<(String, usize)>,
    pub(super) ordinal_word: fn(u64, &str) -> Option<String>,
    pub(super) decade: Option<fn(&[Piece], usize, &Number) -> Option<(String, usize)>>,
    pub(super) quantity: fn(&Number, Unit) -> String,
    pub(super) plain: fn(&[Piece], usize, &Number) -> String,
    pub(super) minus: fn() -> &'static str,
    pub(super) number_word: fn() -> &'static str,
    pub(super) roman_in_context: fn(&[Piece], usize, &str) -> Option<String>,
}
