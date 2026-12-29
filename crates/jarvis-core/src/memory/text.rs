//! The rule a memory item's text follows, whether it is added or corrected.

use jarvis_protocol::{Lang, MEMORY_ITEM_MAX_BYTES, MemoryKind};

use crate::messages;

/// Longest preference, in characters of UTF-8.
///
/// A preference is a short sentence of the user's words, and the
/// longest request kept is [`MEMORY_ITEM_MAX_BYTES`] bytes. The byte limit also applies, so
/// that four recalled items still fit the system prompt's budget whatever
/// the script.
pub(crate) const PREFERENCE_MAX_CHARS: usize = 300;

/// Why a text cannot be a memory item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextRefusal {
    /// Nothing but spaces.
    Empty,
    /// A preference past [`PREFERENCE_MAX_CHARS`], with its characters.
    TooManyCharacters(usize),
    /// Past [`MEMORY_ITEM_MAX_BYTES`], with its bytes.
    TooManyBytes(usize),
}

/// `text` as an item of `kind` keeps it, its spaces collapsed.
pub(crate) fn memory_text(kind: MemoryKind, text: &str) -> Result<String, TextRefusal> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(TextRefusal::Empty);
    }
    if kind == MemoryKind::Preference {
        let characters = text.chars().count();
        if characters > PREFERENCE_MAX_CHARS {
            return Err(TextRefusal::TooManyCharacters(characters));
        }
    }
    if text.len() > MEMORY_ITEM_MAX_BYTES {
        return Err(TextRefusal::TooManyBytes(text.len()));
    }
    Ok(text)
}

impl TextRefusal {
    /// What the settings say to the user, in `lang`.
    pub(crate) fn for_user(self, lang: Lang) -> String {
        match self {
            Self::Empty => messages::memory_refusal_empty(lang),
            Self::TooManyCharacters(_) => messages::memory_refusal_preference_too_long(
                lang,
                i64::try_from(PREFERENCE_MAX_CHARS).unwrap_or(i64::MAX),
            ),
            Self::TooManyBytes(_) => messages::memory_refusal_too_long(lang),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_said_in_the_language_of_the_settings() {
        for (lang, expected) in [
            (Lang::En, "Write the text of the memory."),
            (Lang::Fr, "Écris le texte du souvenir."),
        ] {
            assert_eq!(TextRefusal::Empty.for_user(lang), expected);
        }
        let too_long = TextRefusal::TooManyCharacters(PREFERENCE_MAX_CHARS + 1);
        assert_eq!(
            too_long.for_user(Lang::En),
            "A preference holds 300 characters at most: shorten it."
        );
    }
}
