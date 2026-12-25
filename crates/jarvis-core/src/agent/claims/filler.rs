//! A sentence that opens an answer by announcing a step or saying Jarvis
//! cannot (JAR-499): « Je charge les outils », « Je n'ai pas accès à tes
//! mails » right before the mails. Strict: a sentence that may tell the user
//! something is none of these.

use super::announcements::{ANNOUNCEMENTS, LINKS, NOTHING_TO_CALL, WAITS_FOR_THE_USER};
use super::phrases::{NO_ACTION_AFTER_FUTURE, REFUSAL_CLAIMS};
use super::words::normalize;

/// Announcements the second try does not watch for, so only the output drops
/// them.
const OUTPUT_ONLY: &[&str] = &["je charge", "je récupère", "un instant"];

/// What makes an announcement about loading tools: one of each list.
const LOAD_WORDS: &[&str] = &["charge", "charger", "load", "loading"];
const TOOL_WORDS: &[&str] = &["outil", "outils", "tool", "tools"];

/// The words that make an announcement tell a limit (with any « n't »), so it
/// is kept, and a presentation tell of what is missing.
const LIMITS: &[&str] = &[
    "ne",
    "n",
    "pas",
    "jamais",
    "rien",
    "mais",
    "seulement",
    "uniquement",
    "sauf",
    "hormis",
    "excepté",
    "exception",
    "part",
    "sans",
    "not",
    "never",
    "nothing",
    "but",
    "only",
    "except",
    "without",
];

/// The refusal that the answer itself may prove false.
const NO_ACCESS: &str = "je n'ai pas accès ";

/// How what was asked for is introduced.
const PRESENTATIONS: &[&str] = &["voici ", "voilà "];

/// What may follow them: « Voici comment faire : » presents nothing fetched.
const DETERMINERS: &[&str] = &[
    "le", "la", "les", "l", "un", "une", "des", "mon", "ma", "mes", "ton", "ta", "tes", "son",
    "sa", "ses", "notre", "nos", "votre", "vos", "leur", "leurs", "ce", "cet", "cette", "ces",
];

/// The words that do not count in what a refusal names.
const EMPTY_WORDS: &[&str] = &["du", "de", "d", "au", "aux", "à"];

/// The words that attach something else to what is presented: « les mails
/// qui parlent de ton agenda » presents mails, not the agenda.
const ATTACHES: &[&str] = &[
    "de",
    "d",
    "du",
    "des",
    "à",
    "au",
    "aux",
    "sur",
    "qui",
    "que",
    "qu",
    "dont",
    "où",
    "pour",
    "dans",
    "avec",
    "concernant",
];

/// What an opening sentence does besides answering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agent) enum Opening {
    /// It says the tools are being loaded.
    LoadingTools,
    /// It announces a step.
    Announcement,
    /// It says Jarvis has no access to these words.
    NoAccess(Vec<String>),
    /// Any other refusal.
    Refusal,
}

impl Opening {
    /// Whether this sentence says nothing once `next` follows it, in the
    /// answer of a turn whose calls all succeeded.
    pub(in crate::agent) fn gives_way_to(&self, next: &str) -> bool {
        match self {
            Self::LoadingTools => next.chars().any(char::is_alphabetic),
            Self::Announcement => presented(next).is_some(),
            Self::NoAccess(named) => {
                !named.is_empty()
                    && presented(next)
                        .is_some_and(|given| named.iter().all(|word| given.contains(word)))
            }
            Self::Refusal => false,
        }
    }
}

/// What `sentence` opens with, if it is nothing the user needs on its own: a
/// question, what waits for the user and what a colon goes on with are
/// answers.
pub(in crate::agent) fn opening(sentence: &str) -> Option<Opening> {
    let sentence = normalize(sentence.trim());
    let bare = unlinked(&sentence);
    if bare.contains(':')
        || bare
            .trim_end_matches(['»', '"', '”', ')', ' '])
            .ends_with('?')
        || WAITS_FOR_THE_USER.iter().any(|words| bare.contains(words))
    {
        return None;
    }
    if REFUSAL_CLAIMS
        .iter()
        .any(|claim| after(bare, claim).is_some())
    {
        let named = bare.strip_prefix(NO_ACCESS).and_then(|rest| {
            ["à ", "au ", "aux "]
                .iter()
                .find_map(|to| rest.strip_prefix(to))
        });
        return Some(named.map_or(Opening::Refusal, |named| {
            Opening::NoAccess(content(words(named)))
        }));
    }
    let announced = ANNOUNCEMENTS.iter().any(|pattern| {
        after(bare, pattern).is_some_and(|rest| {
            !NOTHING_TO_CALL
                .iter()
                .chain(NO_ACTION_AFTER_FUTURE)
                .any(|words| after(rest.trim_start(), words).is_some())
        })
    }) || OUTPUT_ONLY.iter().any(|words| after(bare, words).is_some());
    // The whole sentence: the « but » that links it tells a limit too.
    if !announced || tells_a_limit(&sentence) {
        return None;
    }
    let loading = [LOAD_WORDS, TOOL_WORDS]
        .iter()
        .all(|list| words(bare).any(|word| list.contains(&word)));
    Some(if loading {
        Opening::LoadingTools
    } else {
        Opening::Announcement
    })
}

/// Whether `text`, the start of a sentence, may still be an [`opening`].
pub(in crate::agent) fn may_open(text: &str) -> bool {
    let text = normalize(text.trim_start());
    let bare = unlinked(&text);
    LINKS.iter().any(|link| link.starts_with(bare))
        || ANNOUNCEMENTS
            .iter()
            .chain(OUTPUT_ONLY)
            .chain(REFUSAL_CLAIMS)
            .any(|words| words.starts_with(bare))
        || opening(bare).is_some()
}

/// Whether `text`, the start of a sentence, may still present what was asked
/// for.
pub(in crate::agent) fn may_present(text: &str) -> bool {
    let text = normalize(text.trim_start());
    let bare = unlinked(&text);
    PRESENTATIONS
        .iter()
        .any(|words| words.starts_with(bare) || bare.starts_with(words))
}

/// What `sentence` presents, up to what is attached to it, when it presents
/// what was asked for: « Voici tes deux derniers emails : ».
fn presented(sentence: &str) -> Option<Vec<String>> {
    let sentence = normalize(sentence.trim());
    let bare = unlinked(&sentence);
    let rest = PRESENTATIONS
        .iter()
        .find_map(|words| bare.strip_prefix(words))?;
    let determined = words(rest)
        .next()
        .is_some_and(|word| DETERMINERS.contains(&word));
    // The first word is the determiner: another one, or « des » later, opens
    // what is only mentioned (« les mails mentionnant ton agenda »).
    let head = words(rest)
        .skip(1)
        .take_while(|word| !ATTACHES.contains(word) && !DETERMINERS.contains(word));
    (determined && bare.ends_with(':') && !tells_a_limit(bare)).then(|| content(head))
}

/// `sentence` without the words that only link it to the one before.
fn unlinked(mut sentence: &str) -> &str {
    while let Some(rest) = LINKS.iter().find_map(|link| {
        sentence
            .strip_prefix(link)
            .filter(|rest| rest.starts_with([' ', ',']))
    }) {
        sentence = rest.trim_start_matches([' ', ',']);
    }
    sentence
}

/// What follows `words` when `text` starts with them as whole words.
fn after<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.strip_prefix(words)
        .filter(|rest| words.ends_with([' ', '\'']) || !rest.starts_with(char::is_alphanumeric))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn tells_a_limit(sentence: &str) -> bool {
    sentence.contains("n't") || words(sentence).any(|word| LIMITS.contains(&word))
}

/// The words among `words` that name something, plurals ignored.
fn content<'a>(words: impl Iterator<Item = &'a str>) -> Vec<String> {
    words
        .filter(|word| !DETERMINERS.contains(word) && !EMPTY_WORDS.contains(word))
        .map(|word| word.strip_suffix(['s', 'x']).unwrap_or(word).to_owned())
        .collect()
}

#[cfg(test)]
mod tests;
