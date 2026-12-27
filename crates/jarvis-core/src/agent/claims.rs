//! An answer that says it acts, acted, or cannot, and calls no tool.
//!
//! Qwen3.5-9B without thinking knows which tool a request needs (its
//! reasoning says « Je dois appeler listen.pause ») but sometimes writes the
//! intention or a past-tense claim as text and stops: « Je vais mettre en
//! pause l'écoute. », « Je l'ai donc annulé. ». Nothing then happens. Such
//! an answer is asked again once, with a short thinking, which calls the
//! tool: S1 measured 98 % of the tools bench right this way, against 92 %
//! without the second try, and the first word stays at a median of 245 ms,
//! as only 3.5 % of the requests are asked again.
//!
//! It also says it cannot when a tool does it (« Je ne peux pas déplacer un
//! fichier PDF », « je n'ai pas accès aux paramètres »): on the default
//! profile, Qwen3.5-9B `Q4_K_M`, asking those again too took the tools bench
//! from 94 % to 96 %, the first token still at 169 ms median.
//!
//! When the second try still calls no tool, a true refusal passes through,
//! whereas an action claim (« Je l'ai annulé », « C'est fait », « Je vais me
//! souvenir ») is replaced by an honest notice so Jarvis never tells the
//! user an action was carried out when no tool ran (JAR-425).

use jarvis_protocol::Thinking;

mod announcements;
mod files;
mod filler;
mod mail;
mod own;
mod passive;
mod phrases;
mod sight;
mod unseen;
pub(super) mod words;

pub(super) use filler::{Opening, may_open, may_present, opening};
pub(super) use mail::{MailClaim, claimed as mail_claimed};
pub(super) use own::says_it_changed;
pub(super) use sight::{Told, only_denies};

use announcements::{ANNOUNCEMENTS, NOTHING_TO_CALL, WAITS_FOR_THE_USER, announces_after};
use phrases::{
    ACTION_CLAIMS, ACTION_PARTICIPLES, AUXILIARY_ADVERBS, NO_ACTION_AFTER_FUTURE, PRONOUN_ADVERBS,
    PRONOUN_PAST, PUT_DETERMINERS, PUT_PAST, REFUSAL_CLAIMS, SENTENCE_LEADS, WHOLE_SENTENCE_CLAIMS,
};
use words::{normalize, starts_a_word, subordinate};

/// Thinking tokens of the second try: S1's sweet spot on Qwen3.5-9B, 96 % of
/// the tools bench right at 32 tokens against 97 % at 64, the first token at
/// 1.2 s against 1.3 s (`docs/rules/numbers.md`).
pub(super) const SECOND_TRY_THINKING_TOKENS: u32 = 32;

/// What an answer with no tool call claimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// It said it did, noted or will do something (« J'ai annulé… »,
    /// « Je l'ai… », « C'est fait », « Je vais… »): asked again once, and
    /// replaced by an honest notice when the second try still calls no tool
    /// (JAR-425).
    Action,
    /// It said it cannot (« Je ne peux pas… », « Je n'ai pas accès… »,
    /// « Je ne vois pas d'écran »):
    /// asked again once in case a tool can, and kept on the second try when
    /// it really cannot.
    Refusal,
}

/// Which claims a step watches for and cuts when no tool call follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Watch {
    /// First try: any claim (action or refusal) is cut and asked again.
    Any,
    /// Second try after a cut first try: only an action claim is cut and
    /// replaced by an honest notice; a true refusal passes through.
    ActionOnly,
}

/// What the model was given before it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Given {
    /// The request alone.
    #[default]
    Request,
    /// Files too, which the core opened: the answer also tells what they say.
    /// « Le document a été modifié le 3 mars » is then a fact of the file's,
    /// as is a sentence it quotes, and « j'ai ouvert le document » is true.
    Files,
    /// The same, in a turn where a call of the model's was not done and none
    /// that may change something ran: « le rappel est bien programmé » is
    /// about it, not about a file. Every other fact is still the file's.
    FilesThenFailure,
}

/// The thinking to ask an answer again with, when it claimed an action or a
/// refusal, called no tool, and nothing ran or was asked again this turn;
/// `None` otherwise. After a tool ran, « c'est noté » reports it, and a
/// second try could run it twice; with thinking on, the model already
/// thought.
pub(super) fn second_try(
    text: &str,
    given: Given,
    thinking: Thinking,
    acted_or_asked: bool,
) -> Option<Thinking> {
    (!acted_or_asked && thinking == Thinking::Off && claim_given(text, given).is_some())
        .then_some(Thinking::Budget(SECOND_TRY_THINKING_TOKENS))
}

/// What `text` claims, if anything, judged sentence by sentence: a question
/// claims nothing, and an action claim wins over a refusal.
#[must_use]
pub fn claim(text: &str) -> Option<Claim> {
    claim_given(text, Given::Request)
}

/// What `text` claims ([`claim`]), as an answer to `given`.
pub(super) fn claim_given(text: &str, given: Given) -> Option<Claim> {
    let text = normalize(text);
    if given == Given::FilesThenFailure
        && sentences(&files::unquoted(&text))
            .iter()
            .any(|sentence| !asks(sentence) && passive::confirms_a_reminder(sentence))
    {
        return Some(Claim::Action);
    }
    let mut refusal = false;
    for sentence in &sentences(&text) {
        let sentence = sentence.trim();
        if asks(sentence) {
            continue;
        }
        let acts = match given {
            Given::Request => action_in(sentence) || passive::claimed(sentence),
            Given::Files | Given::FilesThenFailure => action_in(&files::own_words(sentence)),
        };
        if acts {
            return Some(Claim::Action);
        }
        refusal |= REFUSAL_CLAIMS
            .iter()
            .any(|pattern| found(sentence, pattern, Future::Any))
            || unseen::claimed(sentence);
    }
    refusal.then_some(Claim::Refusal)
}

/// The sentences of `text`.
fn sentences(text: &str) -> Vec<String> {
    let mut splitter = crate::SentenceSplitter::new();
    let mut sentences = splitter.feed(text);
    sentences.extend(splitter.flush());
    sentences
}

/// Whether `sentence` is a question.
fn asks(sentence: &str) -> bool {
    sentence
        .trim_end()
        .trim_end_matches(['»', '"', ')', ' '])
        .ends_with('?')
}

/// Whether `answer`, given after a tool ran, ends by announcing a step and
/// calls nothing to do it: « Je vais essayer de naviguer vers ta page. » and
/// nothing follows (JAR-527). Only its last sentence counts: what comes
/// before tells what the tool read, and a question hands over to the user. Nor
/// does a colon announce a step: what follows it is the answer (« Je vais
/// faire simple : … »), and what comes after one is reported.
pub(super) fn announces(answer: &str) -> bool {
    let sentences = sentences(&normalize(answer));
    let Some(last) = sentences
        .iter()
        .map(|sentence| sentence.trim())
        .rfind(|sentence| sentence.contains(char::is_alphabetic))
    else {
        return false;
    };
    let told = last.trim_end_matches(['»', '"', '”', ')', ' ']);
    if told.ends_with('?')
        || told.contains(": ")
        || WAITS_FOR_THE_USER.iter().any(|words| last.contains(words))
    {
        return false;
    }
    ANNOUNCEMENTS.iter().any(|pattern| {
        found(last, pattern, Future::NoAction)
            && last.split_once(pattern).is_some_and(|(before, after)| {
                announces_after(before, pattern)
                    && !before.contains(['«', '"', '“'])
                    && !NOTHING_TO_CALL.iter().any(|words| {
                        after.strip_prefix(words).is_some_and(|rest| {
                            !rest.chars().next().is_some_and(char::is_alphanumeric)
                        })
                    })
            })
    })
}

/// Whether `sentence`, normalized, claims an action in the first person, or
/// as a whole (« C'est fait »).
fn action_in(sentence: &str) -> bool {
    let bare = sentence.trim_end_matches(|c: char| !c.is_alphanumeric());
    whole_sentence(bare)
        || put_claim(sentence)
        || ACTION_CLAIMS
            .iter()
            .any(|pattern| found(sentence, pattern, Future::NoAction))
        || PRONOUN_PAST.iter().any(|pattern| {
            sentence.match_indices(pattern).any(|(at, _)| {
                let after = &sentence[at + pattern.len()..];
                // « Je l'ai donc annulé », « je les ai bien supprimés ».
                let after = PRONOUN_ADVERBS
                    .iter()
                    .find_map(|adverb| after.strip_prefix(adverb))
                    .unwrap_or(after);
                starts_a_word(sentence, at)
                    && !subordinate(&sentence[..at])
                    && ACTION_PARTICIPLES
                        .iter()
                        .any(|stem| after.starts_with(stem))
            })
        })
}

/// Whether `bare`, a sentence without its end, is a whole-sentence claim,
/// alone, after a lead word (« Voilà, c'est fait »), or before a comma
/// (« C'est noté, je répondrai en deux phrases »).
fn whole_sentence(bare: &str) -> bool {
    let after_lead = SENTENCE_LEADS.iter().find_map(|lead| {
        bare.strip_prefix(lead)
            .and_then(|rest| rest.strip_prefix(',').or(Some(rest)))
            .filter(|rest| rest.starts_with(' '))
            .map(str::trim_start)
    });
    [Some(bare), after_lead]
        .into_iter()
        .flatten()
        .filter_map(|claim| claim.split([',', ':']).next())
        .any(|claim| WHOLE_SENTENCE_CLAIMS.contains(&claim.trim_end()))
}

/// Whether « j'ai mis » in `sentence` puts something (`PUT_DETERMINERS`).
fn put_claim(sentence: &str) -> bool {
    sentence.match_indices(PUT_PAST).any(|(at, _)| {
        let after = &sentence[at + PUT_PAST.len()..];
        starts_a_word(sentence, at)
            && !subordinate(&sentence[..at])
            && PUT_DETERMINERS.iter().any(|word| after.starts_with(word))
    })
}

/// Whether « je vais » may introduce speech rather than an action.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Future {
    /// Any continuation claims.
    Any,
    /// « Je vais te raconter… », « Je vais bien » claim nothing.
    NoAction,
}

/// Whether `pattern` is in `sentence` as whole words, outside a subordinate
/// clause, and, for « je vais » under `NoAction`, not before what claims no
/// action (`NO_ACTION_AFTER_FUTURE`).
fn found(sentence: &str, pattern: &str, future: Future) -> bool {
    sentence.match_indices(pattern).any(|(at, _)| {
        let end = at + pattern.len();
        let after = &sentence[end..];
        let whole = starts_a_word(sentence, at)
            && (pattern.ends_with([' ', '\''])
                || !after.chars().next().is_some_and(char::is_alphanumeric));
        let no_action = future == Future::NoAction
            && ANNOUNCEMENTS.contains(&pattern)
            && NO_ACTION_AFTER_FUTURE.iter().any(|words| {
                // Whole words (« bien » is not the start of « bientôt »), and
                // no verb after them: « Je vais bien noter » acts.
                after.trim_start().strip_prefix(words).is_some_and(|rest| {
                    !rest.chars().next().is_some_and(char::is_alphanumeric) && !acts_after(rest)
                })
            });
        whole && !no_action && !subordinate(&sentence[..at])
    })
}

/// Whether `rest`, the words after « je vais bien », go on with what it
/// does: an infinitive (« bien noter », « mieux faire ») or « sûr » (« bien
/// sûr, j'annule »).
fn acts_after(rest: &str) -> bool {
    let next: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_alphabetic())
        .collect();
    next == "sûr"
        || ["er", "ir", "re", "oir"]
            .iter()
            .any(|end| next.chars().count() > 3 && next.ends_with(end))
}

/// Whether `text` makes a claim that `watch` watches for.
pub(super) fn matches(text: &str, given: Given, watch: Watch) -> bool {
    match watch {
        Watch::Any => claim_given(text, given).is_some(),
        Watch::ActionOnly => claim_given(text, given) == Some(Claim::Action),
    }
}

/// Whether `text`, the start of an answer, may still begin a claim that
/// `watch` watches for: it is a start of one, or begins with one. « Il fait »
/// cannot; « Je l'ai », « J'ai donc » and « Je n'ai pas » may.
pub(super) fn could_begin(text: &str, watch: Watch) -> bool {
    let text = normalize(text.trim_start());
    if passive::could_begin(&text) {
        return true;
    }
    let starts_or_begins = |pattern: &&str| pattern.starts_with(&text) || text.starts_with(pattern);
    if ACTION_CLAIMS.iter().any(starts_or_begins)
        || WHOLE_SENTENCE_CLAIMS.iter().any(starts_or_begins)
        || PRONOUN_PAST.iter().any(starts_or_begins)
        || starts_or_begins(&PUT_PAST)
        || SENTENCE_LEADS.iter().any(starts_or_begins)
        || AUXILIARY_ADVERBS
            .iter()
            .any(|(with_adverb, _)| with_adverb.starts_with(&text))
    {
        return true;
    }
    watch == Watch::Any
        && (REFUSAL_CLAIMS.iter().any(starts_or_begins) || unseen::could_begin(&text))
}

#[cfg(test)]
mod tests;
