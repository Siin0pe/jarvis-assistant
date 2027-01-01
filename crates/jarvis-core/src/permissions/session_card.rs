//! What a session worded of its own calls (ADR-0238), put on their cards over
//! the gate's words. The gate keeps a connection's card or a prepared plugin's
//! card (JAR-728), never another plugin's card callback.

use jarvis_protocol::{CallCard, CardDetail, Lang, PlannedCall};

use super::sending_card;

/// Puts each of `cards` on the call of `calls` and the sentence of `said` at
/// the same place.
pub(super) fn word(
    calls: &mut [PlannedCall],
    said: &mut [String],
    cards: Vec<Option<CallCard>>,
    lang: Lang,
) {
    for ((planned, said), card) in calls.iter_mut().zip(said).zip(cards) {
        let Some(card) = card else {
            continue;
        };
        planned.value = match card.detail {
            CardDetail::Empty => None,
            CardDetail::Text(text) => Some(text),
            CardDetail::EveryArgument => planned
                .call
                .arguments
                .as_object()
                .map(|arguments| sending_card::whole(arguments, &[], lang)),
        };
        // The title moves into `planned.summary` after copying into the call
        // and the spoken sentence, which each keep their own copy.
        planned.call.summary = Some(card.title.clone());
        said.clone_from(&card.title);
        planned.summary = card.title;
    }
}
