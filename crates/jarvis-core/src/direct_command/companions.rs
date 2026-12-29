//! The words that go with a « oui » or a « non » and mean neither alone, in
//! each language (`fr.rs`, `en.rs`).

use super::{en, fr};

/// What a « oui » may be said with.
pub(super) fn yes() -> impl Iterator<Item = &'static str> {
    fr::YES_COMPANIONS.iter().chain(en::YES_COMPANIONS).copied()
}

/// What a « non » may be said with.
pub(super) fn no() -> impl Iterator<Item = &'static str> {
    fr::NO_COMPANIONS.iter().chain(en::NO_COMPANIONS).copied()
}
