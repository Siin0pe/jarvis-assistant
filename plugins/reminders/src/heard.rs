//! One list from the words of every language, for those heard at once: a
//! language adds its module to `heard!`.

/// Declares each list as the French words followed by the English ones, both
/// named as the list in the `fr` and `en` modules of the caller.
macro_rules! heard {
    ($($(#[$doc:meta])* $visibility:vis $name:ident: $item:ty;)*) => {$(
        $(#[$doc])*
        $visibility static $name: std::sync::LazyLock<Vec<$item>> =
            std::sync::LazyLock::new(|| [fr::$name, en::$name].concat());
    )*};
}

pub(crate) use heard;
