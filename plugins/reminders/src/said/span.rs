//! The lengths a day is counted in.

/// What a day is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Span {
    /// « Trois jours ».
    Days,
    /// « Deux semaines ».
    Weeks,
    /// « Un mois ».
    Months,
    /// « Un an ».
    Years,
}
