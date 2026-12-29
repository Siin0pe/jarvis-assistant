//! The words [`FollowUp::read`](super::FollowUp::read) and
//! [`Exchange::taken_up_by`](super::Exchange::taken_up_by) read, folded as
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

both!(SOUNDS);
both!(COMMON);
