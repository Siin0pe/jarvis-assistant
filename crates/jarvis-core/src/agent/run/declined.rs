//! An account the user said « Pas maintenant » to is not offered again in the
//! conversation (ADR-0134): the model is told on every request that the
//! account can be linked, so without this the card would open at each request
//! about mail. The user still links it by asking for it in words.

use std::sync::Arc;

use jarvis_protocol::{CatalogueId, ChatMessage, ToolCall, ToolCallId, Turn, TurnContext};

use super::super::calls::{USER_REFUSED, refused_result, result_text};
use super::super::prompt::input_text;
use crate::account_tool;
use crate::direct_command::words;

/// What the model reads in the card's place.
pub(super) const DECLINED: &str = "Not run: the user already said « not now » to linking this \
     account. Do not offer it again: say in one short sentence that it is not linked, and that \
     they can ask you to link it whenever they want.";

/// The words that ask to link an account, or take up the offer, as
/// [`words`] folds them. Not « ajoute »: « ajoute un rendez-vous » asks for the
/// agenda, not to link it.
const ASKS_TO_LINK: &[&str] = &[
    "lie",
    "lier",
    "lies",
    "liez",
    "relie",
    "relier",
    "connecte",
    "connecter",
    "connectes",
    "reconnecte",
    "reconnecter",
    "connexion",
    "branche",
    "brancher",
    "associe",
    "associer",
    "oui",
    "vas",
    "finalement",
    "link",
    "connect",
    "reconnect",
    "yes",
    "ok",
];

/// Splits `calls` into those that may run and the answers to each
/// `connections.link` the user declined: in this turn (`messages`), whatever
/// the request, or earlier in the conversation, unless the request asks to
/// link it.
pub(super) fn split(
    calls: Vec<(String, ToolCall)>,
    context: &TurnContext,
    messages: &[ChatMessage],
) -> (Vec<(String, ToolCall)>, Vec<ChatMessage>) {
    let mut run = Vec::with_capacity(calls.len());
    let mut answers = Vec::new();
    for (call_id, call) in calls {
        if account_tool::is_link(&call) && declined(&call, context, messages) {
            answers.push(ChatMessage::Tool {
                call_id,
                text: DECLINED.to_owned(),
            });
        } else {
            run.push((call_id, call));
        }
    }
    (run, answers)
}

fn declined(call: &ToolCall, context: &TurnContext, messages: &[ChatMessage]) -> bool {
    // Arguments that cannot be read are the gate's to refuse.
    let Ok(account) = account_tool::account(call) else {
        return false;
    };
    declined_now(messages)
        || (declined_before(&context.history, account)
            && !asks_to_link(input_text(&context.turn.input)))
}

/// Whether the user refused to link an account in the turn under way: its
/// calls stand in `messages`, while a past turn keeps only those that ran
/// (`prompt/past_turn.rs`). Both accounts count: one « non » is enough for one
/// request.
fn declined_now(messages: &[ChatMessage]) -> bool {
    let refused = result_text(&refused_result(&ToolCallId::new(""), USER_REFUSED));
    let mut links: Vec<&str> = Vec::new();
    messages.iter().any(|message| match message {
        ChatMessage::Assistant { tool_calls, .. } => {
            links = tool_calls
                .iter()
                .filter(|call| call.name == account_tool::CONNECTIONS_LINK)
                .map(|call| call.id.as_str())
                .collect();
            false
        }
        ChatMessage::Tool { call_id, text } => {
            links.contains(&call_id.as_str()) && *text == refused
        }
        ChatMessage::System(_) | ChatMessage::Context(_) | ChatMessage::User(_) => false,
    })
}

/// Whether the last card for `account` in the conversation was refused: a
/// « oui » given since counts more than an older « non ».
fn declined_before(history: &[Arc<Turn>], account: CatalogueId) -> bool {
    history
        .iter()
        .rev()
        .find_map(|turn| {
            let call = turn.tool_calls.iter().rfind(|call| {
                account_tool::is_link(call) && account_tool::account(call) == Ok(account)
            })?;
            // Not the whole result: it also holds its receipt (ADR-0132).
            let refused = refused_result(&call.id, USER_REFUSED);
            // A call with no result was allowed, then cut by « stop ».
            Some(turn.tool_results.iter().any(|result| {
                result.call_id == call.id
                    && result.outcome == refused.outcome
                    && result.content == refused.content
            }))
        })
        .unwrap_or(false)
}

/// Whether `request` asks to link an account: it may name none (« lie ma
/// boîte mail »), and a word too many here only shows a card.
fn asks_to_link(request: &str) -> bool {
    words(request)
        .iter()
        .any(|word| ASKS_TO_LINK.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_request_that_asks_for_the_link_opens_the_card_again() {
        for asked in [
            "Lie ma boîte mail",
            "Connecte-toi à mon Gmail.",
            "Oui, vas-y",
            "link my mailbox",
        ] {
            assert!(asks_to_link(asked), "{asked}");
        }
        for other in [
            "Lis mes mails",
            "Liste mes derniers mails",
            "Ajoute un rendez-vous demain",
            "read my mail",
        ] {
            assert!(!asks_to_link(other), "{other}");
        }
    }
}
