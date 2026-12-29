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
    /// The user speaks over him, past this many words of his echo.
    User(usize),
}

/// What the words of `text`, in `lang`, heard at `now` after its first
/// `echo` words, judged Jarvis's echo by `filter`, are: « stop » or his name
/// among them is the user's at once, and so are an `OverVoice::CutsUnsaid`
/// stop phrase alone after any trailing words of his echo that Jarvis did not
/// say or start to say, or more than [`SHORT_PHRASE_WORDS`] words that are
/// not his; a word or two not his may be one of his misheard, and the next
/// words decide.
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
    {
        return AfterEcho::User(echo);
    }
    if let Some(skip) = unsaid_stop(filter, text, echo, lang) {
        return AfterEcho::User(skip);
    }
    match filter.judge_after(text, echo, lang, now) {
        Heard::Echo => AfterEcho::Echo(count),
        Heard::User | Heard::Nothing => AfterEcho::Unsure,
    }
}

/// If the words of `text` past its first `echo` words are zero or more words
/// Jarvis says or has just said followed by nothing but
/// `OverVoice::CutsUnsaid` stop phrases, not all words Jarvis says or starts
/// to say (so « chut » of his « chute » does not cut him, and « tais-toi »
/// is echo only when he said both), returns how many echo words precede that
/// stop.
fn unsaid_stop(filter: &EchoFilter, text: &str, echo: usize, lang: Lang) -> Option<usize> {
    let heard = words(text, lang);
    let rest = heard.get(echo..)?;
    for from in 0..rest.len() {
        let tail = &rest[from..];
        if is_folded_unsaid_stop(tail) && !tail.iter().all(|word| filter.said_or_begins(word)) {
            return Some(echo + from);
        }
        if !filter.said_word(&rest[from]) {
            break;
        }
    }
    None
}

/// Whether the user's words `said`, in `lang`, stop Jarvis however few they
/// are: « stop » in one of its spellings, or his name.
fn cuts_at_once(said: &str, lang: Lang) -> bool {
    Addressing::names(said)
        || words(said, lang)
            .iter()
            .any(|word| ShortAnswer::of_word(word) == Some(ShortAnswer::Stop))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use jarvis_protocol::{Lang, TurnId};

    use super::{AfterEcho, after_echo};
    use crate::echo::{EchoFilter, EchoSettings};

    fn filter_for(said: &str, now: Instant) -> EchoFilter {
        let mut filter = EchoFilter::new(EchoSettings::default());
        filter.said(&TurnId::new("t1"), said, Lang::Fr, now);
        filter
    }

    #[test]
    fn unsaid_stop_after_trailing_echo_in_one_chunk_advances_echo_and_cuts() {
        let now = Instant::now();
        let filter = filter_for(
            "Demain il fera beau sur toute la région, avec un vent léger.",
            now,
        );
        for (tail, expected) in [
            ("sur toute la chut", AfterEcho::User(7)),
            ("la attends", AfterEcho::User(5)),
            ("sur toute la tais-toi", AfterEcho::User(7)),
            // An unsaid word before the stop means it is not alone after echo.
            ("pas attends", AfterEcho::Unsure),
        ] {
            let text = format!("demain il fera beau {tail}");
            let got = after_echo(&filter, 4, &text, Lang::Fr, now);
            assert_eq!(got, expected, "{tail}");
        }
    }

    #[test]
    fn trailing_echo_keeps_tais_toi_whole_when_jarvis_said_only_tais_and_rejects_chute() {
        let now = Instant::now();
        let tais_only = filter_for("Je me tais demain il fera beau sur toute la région.", now);
        let text = "demain il fera beau sur toute la tais-toi";
        let got = after_echo(&tais_only, 4, text, Lang::Fr, now);
        assert_eq!(got, AfterEcho::User(7));

        let chute = filter_for("Demain la chute des températures commence.", now);
        let got = after_echo(&chute, 1, "demain la chut", Lang::Fr, now);
        assert_eq!(got, AfterEcho::Unsure);
    }
}
