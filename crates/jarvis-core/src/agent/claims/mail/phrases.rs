//! The phrases that claim a mail was sent or written, each language in its
//! module (`fr.rs`, `en.rs`) under the claim rules.

use std::sync::LazyLock;

use super::super::{en, fr};

macro_rules! both {
    ($name:ident) => {
        pub(super) static $name: LazyLock<Vec<&'static str>> =
            LazyLock::new(|| fr::$name.iter().chain(en::$name).copied().collect());
    };
}

both!(MAIL_WORDS);
both!(SENT_ALONE);
both!(MAIL_SENT);
both!(MAIL_WRITTEN);
both!(MAIL_NOT_CLAIMED);
