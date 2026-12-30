//! The rule a memory item's text (and a procedure's task name) follows,
//! whether it is added or corrected.

use jarvis_protocol::{Lang, MEMORY_ITEM_MAX_BYTES, MemoryKind};

use crate::messages;

/// Longest preference or procedure steps, in characters of UTF-8.
///
/// A preference or a procedure is a short text of the user's words, and the
/// longest request kept is [`MEMORY_ITEM_MAX_BYTES`] bytes. The byte limit also applies, so
/// that four recalled items still fit the system prompt's budget whatever
/// the script.
pub(crate) const PREFERENCE_MAX_CHARS: usize = 300;

/// Longest procedure task name, in characters of UTF-8: same short-name bound
/// as mail templates, revision decks and connections (`docs/rules/numbers.md`).
pub(crate) const TASK_MAX_CHARS: usize = 80;

/// Why a text cannot be a memory item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextRefusal {
    /// Nothing but spaces.
    Empty,
    /// A preference or procedure past [`PREFERENCE_MAX_CHARS`], with its characters.
    TooManyCharacters(usize),
    /// Past [`MEMORY_ITEM_MAX_BYTES`], with its bytes.
    TooManyBytes(usize),
}

/// Why a task name cannot name a procedure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TaskRefusal {
    /// Nothing but spaces.
    Empty,
    /// Punctuation alone, with no word a request can match.
    NoWords,
    /// Past [`TASK_MAX_CHARS`], with its characters.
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
    if matches!(kind, MemoryKind::Preference | MemoryKind::Procedure) {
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

/// A procedure's `task` name and `steps` are recalled together, so they hold in
/// [`MEMORY_ITEM_MAX_BYTES`] bytes together, as one item does.
pub(crate) fn procedure_fits(task: &str, steps: &str) -> Result<(), TextRefusal> {
    let bytes = task.len() + steps.len();
    if bytes > MEMORY_ITEM_MAX_BYTES {
        return Err(TextRefusal::TooManyBytes(bytes));
    }
    Ok(())
}

/// `task` as a procedure keeps it, its spaces collapsed.
pub(crate) fn memory_task(task: &str) -> Result<String, TaskRefusal> {
    let task = task.split_whitespace().collect::<Vec<_>>().join(" ");
    if task.is_empty() {
        return Err(TaskRefusal::Empty);
    }
    if !task.chars().any(char::is_alphanumeric) {
        return Err(TaskRefusal::NoWords);
    }
    let characters = task.chars().count();
    if characters > TASK_MAX_CHARS {
        return Err(TaskRefusal::TooManyCharacters(characters));
    }
    if task.len() > MEMORY_ITEM_MAX_BYTES {
        return Err(TaskRefusal::TooManyBytes(task.len()));
    }
    Ok(task)
}

impl TextRefusal {
    /// What the settings say to the user, in `lang`.
    pub(crate) fn for_user(self, kind: MemoryKind, lang: Lang) -> String {
        let max = i64::try_from(PREFERENCE_MAX_CHARS).unwrap_or(i64::MAX);
        match (self, kind) {
            (Self::Empty, _) => messages::memory_refusal_empty(lang),
            (Self::TooManyCharacters(_), MemoryKind::Procedure) => {
                messages::memory_refusal_procedure_too_long(lang, max)
            }
            (Self::TooManyCharacters(_), MemoryKind::Preference | MemoryKind::Request) => {
                messages::memory_refusal_preference_too_long(lang, max)
            }
            (Self::TooManyBytes(_), _) => messages::memory_refusal_too_long(lang),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Lang, MemoryKind, PREFERENCE_MAX_CHARS, TextRefusal};

    #[test]
    fn a_refusal_is_said_in_the_language_of_the_settings() {
        for (lang, expected) in [
            (Lang::En, "Write the text of the memory."),
            (Lang::Fr, "Écris le texte du souvenir."),
        ] {
            let actual = TextRefusal::Empty.for_user(MemoryKind::Request, lang);
            assert_eq!(actual, expected);
        }
        let too_long = TextRefusal::TooManyCharacters(PREFERENCE_MAX_CHARS + 1);
        assert_eq!(
            too_long.for_user(MemoryKind::Preference, Lang::En),
            "A preference holds 300 characters at most: shorten it."
        );
        assert_eq!(
            too_long.for_user(MemoryKind::Procedure, Lang::En),
            "A procedure holds 300 characters at most: shorten it."
        );
        assert_eq!(
            too_long.for_user(MemoryKind::Procedure, Lang::Fr),
            "Une procédure tient en 300 caractères au plus : raccourcis-la."
        );
    }
}
