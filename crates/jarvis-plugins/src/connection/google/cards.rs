//! The permission cards of Google's changes (ADR-0145, ADR-0146, ADR-0148):
//! one module per server, which words a change from its arguments and the
//! name Google gave, and refuses what a card could not show.

mod change;
mod docs;
mod drive;
mod messages;
mod sheets;
mod slides;

use crate::object_lookup::ObjectCards;

pub(super) const DRIVE: ObjectCards = ObjectCards {
    refusal: drive::refusal,
    card: drive::card,
};

pub(super) const SHEETS: ObjectCards = ObjectCards {
    refusal: sheets::refusal,
    card: sheets::card,
};

pub(super) const DOCS: ObjectCards = ObjectCards {
    refusal: docs::refusal,
    card: docs::card,
};

pub(super) const SLIDES: ObjectCards = ObjectCards {
    refusal: slides::refusal,
    card: slides::card,
};
