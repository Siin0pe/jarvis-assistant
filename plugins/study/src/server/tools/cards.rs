//! The schemas of the revision cards' tools: the decks, the cards due today,
//! a card added, and a card reviewed.

use rmcp::model::Tool;

use crate::cards::{DECK_MAX_CHARS, SIDE_MAX_CHARS};

use super::names::StudyTool;

/// The schema of `study.decks`.
pub(super) fn decks() -> Tool {
    Tool::new(
        StudyTool::Decks.name(),
        "List the user's revision card decks, with each deck's cards and the cards due today. \
         Then study.cards_due to review them.",
        rmcp::object!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }),
    )
}

/// The schema of `study.cards_due`.
pub(super) fn cards_due() -> Tool {
    Tool::new(
        StudyTool::CardsDue.name(),
        "List the revision cards due today, the longest waiting first, each with its number, its \
         question and its answer. To review them aloud, ask one question at a time, never say \
         the answer before the user gives theirs, then call study.review_card with whether they \
         knew it.",
        rmcp::object!({
            "type": "object",
            "properties": {
                "deck": {
                    "type": "string",
                    "description": "One deck's name, as study.decks gives it; every deck when left out."
                }
            },
            "additionalProperties": false
        }),
    )
}

/// The schema of `study.add_card`.
pub(super) fn add_card() -> Tool {
    Tool::new(
        StudyTool::AddCard.name(),
        "Add a revision card, a short question and its answer, to a deck; a deck that does not \
         exist starts with it. The card is due today, then comes back further apart each time \
         the user knows it.",
        rmcp::object!({
            "type": "object",
            "properties": {
                "deck": {
                    "type": "string",
                    "maxLength": DECK_MAX_CHARS,
                    "description": "The deck's name, for example the course's subject."
                },
                "front": {
                    "type": "string",
                    "maxLength": SIDE_MAX_CHARS,
                    "description": "The question, on one line."
                },
                "back": {
                    "type": "string",
                    "maxLength": SIDE_MAX_CHARS,
                    "description": "The answer, on one line."
                }
            },
            "required": ["deck", "front", "back"],
            "additionalProperties": false
        }),
    )
}

/// The schema of `study.review_card`.
pub(super) fn review_card() -> Tool {
    Tool::new(
        StudyTool::ReviewCard.name(),
        "Count one review of a revision card: known, it comes back later; not known, it comes \
         back tomorrow. Its number comes from study.cards_due.",
        rmcp::object!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "integer",
                    "minimum": 1,
                    "description": "The card's number, as study.cards_due gives it."
                },
                "known": {
                    "type": "boolean",
                    "description": "Whether the user knew the answer."
                }
            },
            "required": ["id", "known"],
            "additionalProperties": false
        }),
    )
}
