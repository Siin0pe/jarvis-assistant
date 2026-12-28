//! The phrases a claim is read from, each language in its module (`fr.rs`,
//! `en.rs`), combined for the claim rules.

use std::sync::LazyLock;

use super::{en, fr};

macro_rules! both {
    ($name:ident) => {
        pub(super) static $name: LazyLock<Vec<&'static str>> =
            LazyLock::new(|| fr::$name.iter().chain(en::$name).copied().collect());
    };
}

pub(super) static AUXILIARY_ADVERBS: LazyLock<Vec<(&'static str, &'static str)>> =
    LazyLock::new(|| {
        fr::AUXILIARY_ADVERBS
            .iter()
            .chain(en::AUXILIARY_ADVERBS)
            .copied()
            .collect()
    });

both!(ACTION_CLAIMS);
both!(WHOLE_SENTENCE_CLAIMS);
both!(SENTENCE_LEADS);
both!(PUT_PAST);
both!(PUT_DETERMINERS);
both!(PRONOUN_PAST);
both!(PRONOUN_ADVERBS);
both!(ACTION_PARTICIPLES);
both!(THING_DETERMINERS);
both!(OWN_THINGS);
both!(PASSIVE_AUXILIARIES);
both!(NO_ACTION_AFTER_FUTURE);
both!(SUBORDINATORS);
both!(REFUSAL_CLAIMS);

/// The participles of a passive claim in English, beside the French ones of
/// [`ACTION_PARTICIPLES`].
pub(super) static PASSIVE_PARTICIPLES_EN: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    fr::PASSIVE_PARTICIPLES
        .iter()
        .chain(en::PASSIVE_PARTICIPLES)
        .copied()
        .collect()
});
