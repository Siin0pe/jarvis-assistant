//! « Je l'annule maintenant », « je créerai un minuteur »: a change said in
//! the present or the future, and never called (JAR-635). It adds no verb:
//! both tenses are read from the participles of `fr::CHANGED`. It counts only
//! on what Jarvis acts on, a pronoun or a thing of its own: « je te crée une
//! histoire » and « j'ajoute que… » claim nothing.

use super::files::unquoted;
use super::fr;
use super::phrases::{PRONOUN_ADVERBS, PUT_DETERMINERS};
use super::words::{own_thing, starts_a_word, subordinate, whole};

/// The sentences of `answer`, normalized, where such a change counts: what it
/// quotes is someone else's, and what follows a question waits for its answer
/// (« À quelle heure ? Je créerai le rappel ensuite. »).
pub(super) fn own_sentences(answer: &str) -> Vec<String> {
    let mut splitter = crate::SentenceSplitter::new();
    let mut sentences = splitter.feed(&unquoted(answer));
    sentences.extend(splitter.flush());
    sentences
        .into_iter()
        .take_while(|sentence| !sentence.trim_end().ends_with('?'))
        .collect()
}

/// Whether `sentence`, one of [`own_sentences`], says Jarvis changes or will
/// change something, without waiting for the user (« dis-moi lequel et je
/// l'annule ») nor reporting what follows a colon.
pub(super) fn claimed(sentence: &str) -> bool {
    let sentence = sentence.trim();
    !fr::WAITING.iter().any(|word| whole(sentence, word))
        && fr::SUBJECT.iter().any(|subject| {
            sentence.match_indices(subject).any(|(at, _)| {
                let before = &sentence[..at];
                // « Je vois ton minuteur et je l'annule » waits for no one.
                let ordered = before.ends_with(fr::AFTER_AN_ORDER)
                    && !fr::SUBJECT.iter().any(|own| before.starts_with(own));
                starts_a_word(sentence, at)
                    && !subordinate(before)
                    && !ordered
                    && !before.contains(": ")
                    && changes(&sentence[at + subject.len()..])
            })
        })
}

/// Whether `text`, normalized, the start of an answer, may still open so.
pub(super) fn could_begin(text: &str) -> bool {
    fr::SUBJECT.iter().any(|subject| {
        subject.starts_with(text)
            || text.strip_prefix(subject).is_some_and(|after| {
                let (_, verb) = split_pronouns(after);
                fr::OBJECTS.iter().any(|object| object.starts_with(verb))
                    || stems().any(|stem| stem.starts_with(verb) || verb.starts_with(stem))
            })
    })
}

/// Whether `after`, the words after « je », change something: « l'annule »,
/// « te les supprimerai », « créerai un nouveau minuteur ».
fn changes(after: &str) -> bool {
    let (named, verb) = split_pronouns(after);
    stems().any(|stem| {
        verb.strip_prefix(stem)
            .and_then(|end| end.strip_prefix("erai").or_else(|| end.strip_prefix('e')))
            .filter(|rest| !rest.starts_with(char::is_alphanumeric))
            .is_some_and(|rest| named || opens_with_own_thing(rest.trim_start()))
    })
}

/// The stems of the verbs that change something, all of them regular ones in
/// « -er »: « annul » from « annulé ».
fn stems() -> impl Iterator<Item = &'static str> {
    fr::CHANGED
        .iter()
        .filter_map(|participle| participle.strip_suffix('é'))
}

/// `after` without the pronouns before its verb, and whether one of them is
/// the object: « te l' » names it, « te » does not.
fn split_pronouns(after: &str) -> (bool, &str) {
    let strip = |pronouns: &[&str], text| {
        pronouns
            .iter()
            .find_map(|pronoun| str::strip_prefix(text, pronoun))
    };
    let after = strip(fr::RECIPIENTS, after).unwrap_or(after);
    strip(fr::OBJECTS, after).map_or((false, after), |verb| (true, verb))
}

/// Whether `rest` opens with a thing Jarvis acts on, one word at most before
/// it: « le rappel », « donc un nouveau minuteur ».
fn opens_with_own_thing(rest: &str) -> bool {
    let rest = PRONOUN_ADVERBS
        .iter()
        .find_map(|adverb| rest.strip_prefix(adverb))
        .unwrap_or(rest);
    PUT_DETERMINERS
        .iter()
        .filter_map(|determiner| rest.strip_prefix(determiner))
        .any(|group| {
            group
                .split(|c: char| !c.is_alphanumeric())
                .take(2)
                .any(own_thing)
        })
}
