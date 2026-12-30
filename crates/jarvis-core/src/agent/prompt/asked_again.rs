//! A request that asks again what a tool answered earlier in the
//! conversation: the earlier answer is out of date, and the model would
//! repeat it (JAR-494).

use jarvis_protocol::{ToolOutcome, Turn};

use crate::direct_command::words;
use crate::listen::Exchange;

/// Most words of a short follow-up that asks the same of something else
/// (« Et à New York ? », `docs/rules/numbers.md`).
const REPLY_WORDS: usize = 4;

/// Follows a request that takes up an earlier turn a tool answered: asked
/// again, the model repeats its earlier answer instead of reading again
/// (JAR-494). Beside the request, because the same rule in the system prompt
/// changes nothing (0 of 4 read again, against 4 of 4 here); and only then,
/// because after any request it makes the model call tools for nothing.
pub(super) const EARLIER_ANSWERS: &str = "\n\n[Jarvis: the answers above are from earlier and \
may be out of date. If this request asks for what the user has now, call the tool again.]";

/// What a request is to a past turn whose answer rests on what a tool read
/// then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AskedAgain {
    /// On something else, or no tool answered the turn.
    No,
    /// It takes up the turn: the answer stays, said to be out of date.
    TakenUp,
    /// The same words: the new answer replaces the old one, which the model
    /// would copy even when told it is out of date.
    SameWords,
}

impl AskedAgain {
    /// What `request` is to `past`, whose request was `asked`; `last` when
    /// `past` is the turn just before it.
    pub(super) fn of(request: &str, asked: &str, past: &Turn, last: bool) -> Self {
        let a_tool_ran = past
            .tool_results
            .iter()
            .any(|result| result.outcome == ToolOutcome::Done);
        let exchange = Exchange {
            request: asked,
            answer: &past.output,
        };
        let taken_up = exchange.taken_up_by(request) || (last && goes_on(request));
        if !a_tool_ran || !taken_up {
            Self::No
        } else if words(asked) == words(request) {
            Self::SameWords
        } else {
            Self::TakenUp
        }
    }
}

/// Whether `request` asks the same of something else in a few words, « Et à
/// New York ? »: it shares no word with the turn before, and the model made
/// the answer up from it (JAR-497). Not thanks, « et merci ».
fn goes_on(request: &str) -> bool {
    let words = words(request);
    // Either language's opener, and no thanks of either: « et thanks ».
    words.len() <= REPLY_WORDS
        && words
            .first()
            .is_some_and(|first| [super::fr::AND, super::en::AND].contains(&first.as_str()))
        && !words.iter().any(|word| {
            super::fr::THANKS
                .iter()
                .chain(super::en::THANKS)
                .any(|thanks| word == thanks)
        })
}
