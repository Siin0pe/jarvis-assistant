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

pub(crate) const DRIVE: ObjectCards = ObjectCards {
    refusal: drive::refusal,
    card: drive::card,
};

pub(crate) const SHEETS: ObjectCards = ObjectCards {
    refusal: sheets::refusal,
    card: sheets::card,
};

pub(crate) const DOCS: ObjectCards = ObjectCards {
    refusal: docs::refusal,
    card: docs::card,
};

pub(crate) const SLIDES: ObjectCards = ObjectCards {
    refusal: slides::refusal,
    card: slides::card,
};

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CallRefusal, PluginId, ToolCall, ToolCallId};
    use serde_json::json;

    use super::*;

    fn refusal(cards: &ObjectCards, tool: &str) -> Option<CallRefusal> {
        (cards.refusal)(&ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("mcp:google"),
            tool: tool.to_owned(),
            arguments: json!({}),
            decision: None,
            summary: None,
            label: None,
        })
    }

    #[test]
    fn only_drive_lets_an_allowed_change_skip_its_argument_check() {
        for (cards, tool) in [
            (&SHEETS, "update_values"),
            (&DOCS, "append_to_doc"),
            (&SLIDES, "add_slide"),
        ] {
            assert!(
                matches!(refusal(cards, tool), Some(CallRefusal::Always(_))),
                "{tool}"
            );
        }
        assert!(matches!(
            refusal(&DRIVE, "trash_file"),
            Some(CallRefusal::BeforeCard(_))
        ));
    }
}
