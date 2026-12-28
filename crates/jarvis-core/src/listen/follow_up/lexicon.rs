//! The words [`FollowUp::read`](super::FollowUp::read) reads, folded as
//! `words` folds them: lower case, without accents, apostrophes written `'`.
//! Each language's words live in its own module (`fr.rs`, `en.rs`); the rule
//! reads the words of both, as a transcript may be in either language.

mod en;
mod fr;

use std::sync::LazyLock;

macro_rules! both {
    ($name:ident) => {
        pub(super) static $name: LazyLock<Vec<&'static str>> =
            LazyLock::new(|| fr::$name.iter().chain(en::$name).copied().collect());
    };
}

both!(YOU);
both!(ASKS_YOU);
both!(PLEASE);
both!(FILLERS);
both!(SOUNDS);
both!(IMPERATIVES);
both!(COMMON);
