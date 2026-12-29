//! The user's words heard over Jarvis's voice, in an utterance that began on
//! his echo: the speech detector hears what the echo canceller leaves of
//! his voice as speech, so the user's words come in the same utterance, after
//! words already judged his.

use std::time::Instant;

use jarvis_protocol::Lang;

use crate::answer::{ShortAnswer, is_folded_unsaid_stop};
use crate::echo::{EchoFilter, Heard, SHORT_PHRASE_WORDS, after_words, words};
use crate::wake::Addressing;

/// What follows the words of an utterance judged Jarvis's echo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AfterEcho {
    /// His echo still: the utterance holds this many words.
    Echo(usize),
    /// A word or two not his: one of his misheard, or the user's first.
    Unsure,
    /// The user speaks over him.
    User,
}

/// What the words of `text`, in `lang`, heard at `now` after its first
/// `echo` words, judged Jarvis's echo by `filter`, are: « stop » or his name
/// among them is the user's at once, and so are an `OverVoice::CutsUnsaid`
/// stop phrase alone that Jarvis did not say or start to say, or more than
/// [`SHORT_PHRASE_WORDS`] words that are not his; a word or two not his may
/// be one of his misheard, and the next words decide.
pub(super) fn after_echo(
    filter: &EchoFilter,
    echo: usize,
    text: &str,
    lang: Lang,
    now: Instant,
) -> AfterEcho {
    let (count, unsaid) = filter.unsaid_after(text, echo, lang);
    if unsaid > SHORT_PHRASE_WORDS
        || (unsaid > 0 && cuts_at_once(after_words(text, echo, lang), lang))
        || unsaid_stop(filter, text, echo, lang)
    {
        return AfterEcho::User;
    }
    match filter.judge_after(text, echo, lang, now) {
        Heard::Echo => AfterEcho::Echo(count),
        Heard::User | Heard::Nothing => AfterEcho::Unsure,
    }
}

/// Whether the words of `text` past its first `echo` words are nothing but
/// `OverVoice::CutsUnsaid` stop phrases, at least one, and not all words
/// Jarvis says or starts to say (so « chut » of his « chute » does not cut
/// him, and « tais-toi » is echo only when he said both).
fn unsaid_stop(filter: &EchoFilter, text: &str, echo: usize, lang: Lang) -> bool {
    let heard = words(text, lang);
    let Some(rest) = heard.get(echo..) else {
        return false;
    };
    is_folded_unsaid_stop(rest) && !rest.iter().all(|word| filter.said_or_begins(word))
}

/// Whether the user's words `said`, in `lang`, stop Jarvis however few they
/// are: « stop » in one of its spellings, or his name.
fn cuts_at_once(said: &str, lang: Lang) -> bool {
    Addressing::names(said)
        || words(said, lang)
            .iter()
            .any(|word| ShortAnswer::of_word(word) == Some(ShortAnswer::Stop))
}
