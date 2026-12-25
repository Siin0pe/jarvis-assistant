//! The rule a memory item's text follows, whether it is added or corrected.

use jarvis_protocol::{MEMORY_ITEM_MAX_BYTES, MemoryKind};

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
    /// What the settings say to the user.
    pub(crate) fn for_user(self) -> String {
        match self {
            Self::Empty => "Écris le texte du souvenir.".to_owned(),
            Self::TooManyCharacters(_) => format!(
                "Une préférence tient en {PREFERENCE_MAX_CHARS} caractères au plus : raccourcis-la."
            ),
            Self::TooManyBytes(_) => "Ce texte est trop long : raccourcis-le.".to_owned(),
        }
    }
}
