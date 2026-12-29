//! The words the claim rules read, each language in its module (`fr.rs`,
//! `en.rs`), combined. A phrase is kept as its words ([`split`]).

use std::sync::LazyLock;

use super::words::split;
use super::{en, fr};

macro_rules! words {
    ($($name:ident),* $(,)?) => {
        $(pub(super) static $name: LazyLock<Vec<&'static str>> =
            LazyLock::new(|| fr::$name.iter().chain(en::$name).copied().collect());)*
    };
}

macro_rules! phrases {
    ($($name:ident),* $(,)?) => {
        $(pub(super) static $name: LazyLock<Vec<Vec<&'static str>>> =
            LazyLock::new(|| fr::$name.iter().chain(en::$name).map(|phrase| split(phrase)).collect());)*
    };
}

words!(
    CHANGES,
    DOES,
    LOOKS,
    KEEPS,
    WRITES,
    ASKS_FOR_WORDS,
    REMINDS,
    PLACES,
    INTO,
    DRAFTS,
    NO_STEP,
    BETWEEN,
    PAST,
    THAT,
    DETERMINERS,
    ANY,
    THINGS,
    BY,
    SUBORDINATORS,
    ON_SCREEN,
    MAILS,
    SENT,
    WRITTEN,
    IS,
    MAIL_ADVERBS,
    TO_YOU,
    MAIL_NOT_CLAIMED,
    A_MOMENT,
);
phrases!(
    SUBJECTS,
    PHRASES,
    WHOLE,
    IT_IS,
    NO_CLAIM,
    LEADS,
    WAITS,
    IF_YOU,
    TELL_ME,
    NO_WAIT,
    WAITS_AFTER,
    GIVE_ME,
    TRIES,
    TO_COME,
    PASSIVE,
    REFUSALS,
    NOT_SEEN,
    NOT_ATTACHED,
    SENT_ALONE,
);

/// The ends of an adverb, in each language.
pub(super) const ADVERB_ENDS: [&str; 2] = [fr::ADVERB_END, en::ADVERB_END];

/// The end of a verb that advises.
pub(super) const ADVICE_END: &str = fr::ADVICE_END;
