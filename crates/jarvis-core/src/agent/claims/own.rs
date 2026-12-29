//! What Jarvis says it does, did or will do: « je l'annule », « j'ai donc
//! annulé », « je vais essayer de l'annuler », « c'est annulé », « le rappel
//! a été annulé ». Each language's verbs, sorted by what they do, and the few
//! words that may stand around them.

use super::phrases::{
    A_MOMENT, ADVERB_ENDS, ADVICE_END, ANY, ASKS_FOR_WORDS, BETWEEN, BY, CHANGES, DETERMINERS,
    DOES, DRAFTS, GIVE_ME, IF_YOU, INTO, IS, IT_IS, KEEPS, LEADS, LOOKS, NO_CLAIM, NO_STEP,
    NO_WAIT, ON_SCREEN, PASSIVE, PAST, PHRASES, PLACES, REMINDS, SUBJECTS, TELL_ME, THAT, THINGS,
    TO_COME, TRIES, WAITS, WAITS_AFTER, WHOLE, WRITES,
};
use super::words::{after, holds, is_one, may_become, may_start};

/// What a verb of Jarvis's does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    /// It changes something the user has: no tool that only reads does it.
    Changes,
    /// It does anything else a tool does.
    Does,
    /// It only looks at something, as the core does with the files it opens.
    Looks,
    /// It keeps something in mind, or only reports it (« je note trois
    /// rendez-vous »).
    Keeps,
    /// It tries something no list names (« laisse-moi réfléchir »): a step only
    /// after a reading.
    Tries,
    /// It gives the user words, which the answer itself may hold.
    Writes,
}

/// A verb said in the first person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Said {
    pub(super) act: Act,
    /// « J'ai annulé », against « j'annule » and « je vais annuler ».
    pub(super) past: bool,
    /// « Je vois que… », « j'ajoute que… »: it may only report.
    pub(super) that: bool,
    /// « J'ai ouvert la pièce jointe », against « j'ai ouvert Spotify ».
    pub(super) looked_at_a_thing: bool,
}

/// The verbs `words`, a sentence, says in the first person where one of its
/// clauses opens. What follows a colon is what the answer gives, not what
/// Jarvis does, unless only « d'accord » comes before it; a step that waits for
/// the user is an offer, and what comes after a step seldom makes it wait.
pub(super) fn said(words: &[&str]) -> Vec<Said> {
    if holds(words, &NO_CLAIM) {
        return Vec::new();
    }
    let lead = words.len() - after_each_lead(words).last().map_or(0, <[&str]>::len);
    let end = words[lead..]
        .iter()
        .position(|word| *word == ":")
        .map_or(words.len(), |at| lead + at);
    let own = &words[..end];
    let waits = |at: usize| {
        let (before, after) = words.split_at(at);
        waits_after(before) || waits_before(after)
    };
    (0..own.len())
        .filter(|&at| opens_a_clause(&own[..at]))
        .filter_map(|at| {
            let words = &own[at..];
            if after(words, &PHRASES).is_some() {
                return (!waits(at)).then_some(Said {
                    act: Act::Does,
                    past: false,
                    that: false,
                    looked_at_a_thing: false,
                });
            }
            verb(after(words, &SUBJECTS)?, to_come(words)).filter(|said| said.past || !waits(at))
        })
        .collect()
}

/// Whether what comes `before` a step makes it wait for the user.
fn waits_after(before: &[&str]) -> bool {
    // « Une petite seconde » is three words, « le nombre de minutes » four.
    let asks_for_a_thing = |at: usize| {
        after(&before[at..], &GIVE_ME)
            .is_some_and(|asked| !asked.iter().take(3).any(|word| is_one(word, &A_MOMENT)))
    };
    [&WAITS, &IF_YOU, &TELL_ME]
        .iter()
        .any(|phrases| holds(before, phrases))
        || (0..before.len()).any(asks_for_a_thing)
}

/// Whether what comes after a step, its verb first in `rest`, makes it wait for
/// the user: « je l'annule si tu veux, dis-moi », not « je l'annule, dis-moi si
/// tu en veux un autre » nor « je l'annule, si tu veux le garder, dis-moi ».
fn waits_before(rest: &[&str]) -> bool {
    let own = (0..rest.len())
        .find(|&at| rest[at] == "," || after(&rest[at..], &TELL_ME).is_some())
        .unwrap_or(rest.len());
    holds(rest, &WAITS_AFTER) || (holds(&rest[..own], &IF_YOU) && !holds(rest, &NO_WAIT))
}

/// What a verb no list names does after the first of `words`: a step after « je
/// vais » or « j'essaie », nothing after « je ».
fn to_come(words: &[&str]) -> Option<Act> {
    if after(words, &TO_COME).is_some() {
        Some(Act::Does)
    } else {
        after(words, &TRIES).map(|_| Act::Tries)
    }
}

/// The verb that `words`, after « je », lead to, which does `unlisted` when no
/// list names it ([`to_come`]).
fn verb(words: &[&str], mut unlisted: Option<Act>) -> Option<Said> {
    let mut past = false;
    for (at, word) in words.iter().enumerate() {
        let next = &words[at + 1..];
        if let Some(act) = act_of(word) {
            let past = past || word.ends_with("ed");
            return Some(Said {
                act,
                past,
                that: next.first().is_some_and(|next| is_one(next, &THAT)),
                looked_at_a_thing: act == Act::Looks
                    && past
                    && next.first().is_none_or(|next| {
                        !next.contains(char::is_alphanumeric)
                            || [&DETERMINERS, &ANY, &INTO]
                                .iter()
                                .any(|list| is_one(next, list))
                    }),
            });
        }
        if !between(word) {
            let step = word.contains(char::is_alphanumeric) && !is_one(word, &NO_STEP);
            return unlisted.filter(|_| step).map(|act| Said {
                act,
                past: false,
                that: false,
                looked_at_a_thing: false,
            });
        }
        past |= is_one(word, &PAST);
        unlisted = to_come(&words[at..]).or(unlisted);
    }
    None
}

/// What `word` does, if it is one of Jarvis's verbs. « Je remplacerais » is
/// advice.
fn act_of(word: &str) -> Option<Act> {
    if word.ends_with(ADVICE_END) {
        return None;
    }
    [
        (&CHANGES, Act::Changes),
        (&DOES, Act::Does),
        (&LOOKS, Act::Looks),
        (&KEEPS, Act::Keeps),
        (&WRITES, Act::Writes),
    ]
    .into_iter()
    .find_map(|(verbs, act)| is_one(word, verbs).then_some(act))
}

fn between(word: &str) -> bool {
    is_one(word, &BETWEEN) || ADVERB_ENDS.iter().any(|end| word.ends_with(end))
}

/// Whether a clause opens after `before`: at the start, after a mark, or after
/// a word such as « et ». « Si je l'annule » and « tu veux que je l'annule »
/// open none.
fn opens_a_clause(before: &[&str]) -> bool {
    before.last().is_none_or(|last| {
        !last.contains(char::is_alphanumeric) || LEADS.iter().any(|lead| before.ends_with(lead))
    })
}

/// Whether `words`, a sentence, opens with « c'est fait », alone or before a
/// comma.
pub(super) fn claims_as_a_whole(words: &[&str]) -> bool {
    after_each_lead(words).any(|rest| ends(after(rest, &WHOLE)) || ends(it_is_changed(rest)))
}

/// Whether `words`, a sentence, says « le rappel a été supprimé » (JAR-484).
/// « Le château a été créé en 1200 » is no thing of Jarvis's, and « l'image a
/// été créée par Monet » names another.
pub(super) fn says_a_thing_changed(words: &[&str]) -> bool {
    after_each_lead(words).any(|rest| {
        opens_with_a_thing(rest)
            && (0..rest.len()).any(|at| {
                after(&rest[at..], &PASSIVE)
                    .and_then(<[&str]>::split_first)
                    .is_some_and(|(verb, next)| {
                        act_of(verb).is_some_and(|act| act != Act::Writes)
                            && !next.first().is_some_and(|next| is_one(next, &BY))
                    })
            })
    })
}

/// Whether `words`, an answer's sentence, speaks of a draft, which only Jarvis
/// makes when the user asks for a mail.
pub(super) fn speaks_of_a_draft(words: &[&str]) -> bool {
    words.iter().any(|word| is_one(word, &DRAFTS))
}

/// `words`, then what follows each of the words that open it (« Voilà, ok,
/// c'est fait »), without the marks of a list or of bold text.
pub(super) fn after_each_lead<'a, 't>(words: &'a [&'t str]) -> impl Iterator<Item = &'a [&'t str]> {
    let marks = words
        .iter()
        .take_while(|word| matches!(**word, "*" | "-" | "#" | "_" | "•"))
        .count();
    std::iter::successors(Some(&words[marks..]), |rest| {
        let next = after(rest, &LEADS)?;
        Some(
            next.strip_prefix(&[","])
                .or(next.strip_prefix(&[":"]))
                .unwrap_or(next),
        )
    })
}

/// Whether the user's `request` asks only for words: no other step, before or
/// after (« rappelle-moi d'écrire à Paul », « … et ouvre Word »), and nothing
/// of the computer's to read or to write in. What follows a colon is the text
/// it gives.
pub(super) fn asks_for_words(request: &[&str]) -> bool {
    let own = request
        .split(|word| *word == ":")
        .next()
        .unwrap_or_default();
    let Some(asked) = own.iter().position(|word| is_one(word, &ASKS_FOR_WORDS)) else {
        return false;
    };
    let another_step = own.iter().enumerate().any(|(at, word)| {
        ((at < asked && !tells(&own[..at])) || opens_a_clause(&own[..at]))
            && (is_one(word, &REMINDS) || act_of(word).is_some_and(|act| act != Act::Writes))
    });
    let of_the_computer = own.iter().enumerate().any(|(at, word)| {
        is_one(word, &ON_SCREEN)
            || ((at == asked || is_one(word, &INTO)) && opens_with_a_place(&own[at + 1..]))
    });
    !another_step && !of_the_computer
}

/// Whether the verb after `before` tells what its user did (« j'ai annulé la
/// réunion », « la réunion est annulée, écris à Paul »), and asks for nothing.
fn tells(before: &[&str]) -> bool {
    before.last().is_some_and(|last| {
        is_one(last, &PAST) || is_one(last, &IS) || after(&[*last], &SUBJECTS).is_some()
    })
}

/// Whether the clause ends before `rest`, if any.
fn ends(rest: Option<&[&str]>) -> bool {
    rest.is_some_and(|rest| {
        rest.first()
            .is_none_or(|next| !next.contains(char::is_alphanumeric))
    })
}

/// What follows « c'est annulé » in `words`.
fn it_is_changed<'a, 't>(words: &'a [&'t str]) -> Option<&'a [&'t str]> {
    IT_IS.iter().find_map(|it_is| {
        let (verb, rest) = after(words, std::slice::from_ref(it_is))?.split_first()?;
        is_one(verb, &CHANGES).then_some(rest)
    })
}

/// Whether `words` open with a determiner, then a thing Jarvis acts on,
/// singular or plural.
fn opens_with_a_thing(words: &[&str]) -> bool {
    noun(words, &[&DETERMINERS]).is_some_and(is_a_thing)
}

/// Whether `words` open with such a thing, or with a place it writes in.
fn opens_with_a_place(words: &[&str]) -> bool {
    noun(words, &[&DETERMINERS, &ANY]).is_some_and(|noun| is_a_thing(noun) || is_one(noun, &PLACES))
}

/// The word after the one of `determiners` that opens `words`.
fn noun<'t>(words: &[&'t str], determiners: &[&[&str]]) -> Option<&'t str> {
    match words {
        [first, noun, ..] if determiners.iter().any(|list| is_one(first, list)) => Some(noun),
        _ => None,
    }
}

fn is_a_thing(noun: &str) -> bool {
    let singular = noun.strip_suffix(['s', 'x']).unwrap_or(noun);
    is_one(noun, &THINGS) || is_one(singular, &THINGS)
}

/// Whether `words`, the start of an answer, may still claim an action: « Je
/// l'ai », « Voilà, c' » and « Le rap » may, « Il fait » and « Je suis là »
/// cannot. `cut`: the last word may go on.
pub(super) fn could_begin(words: &[&str], cut: bool) -> bool {
    claims_as_a_whole(words) || after_each_lead(words).any(|rest| may_claim(rest, cut))
}

fn may_claim(words: &[&str], cut: bool) -> bool {
    let [first, second @ ..] = words else {
        return true;
    };
    let starts = [&PHRASES, &WHOLE, &IT_IS, &LEADS, &SUBJECTS]
        .into_iter()
        .flat_map(|phrases| phrases.iter())
        .any(|phrase| words.len() <= phrase.len() && may_start(words, phrase));
    let is_changed = IT_IS.iter().any(|it_is| {
        after(words, std::slice::from_ref(it_is))
            .is_some_and(|rest| matches!(rest, [verb] if may_be_a_verb(verb)))
    });
    starts
        || is_changed
        || after(words, &PHRASES).is_some()
        || after(words, &SUBJECTS).is_some_and(|rest| may_reach_a_verb(rest, to_come(words), cut))
        || match second {
            [] => DETERMINERS.iter().any(|entry| may_become(first, entry)),
            [noun, ..] => {
                opens_with_a_thing(words)
                    || (is_one(first, &DETERMINERS)
                        && second.len() == 1
                        && THINGS.iter().any(|thing| may_become(noun, thing)))
            }
        }
}

/// Whether `words`, after « je », lead to a verb of Jarvis's, or still may.
fn may_reach_a_verb(words: &[&str], unlisted: Option<Act>, cut: bool) -> bool {
    let Some((last, before)) = words.split_last() else {
        return true;
    };
    if verb(words, unlisted).is_some() {
        return true;
    }
    let to_come =
        unlisted.is_some() || (0..before.len()).any(|at| to_come(&before[at..]).is_some());
    before.iter().all(|word| between(word))
        && (between(last)
            || (cut
                && (to_come
                    || may_be_a_verb(last)
                    || BETWEEN.iter().any(|word| may_become(last, word)))))
}

fn may_be_a_verb(word: &str) -> bool {
    act_of(word).is_some()
        || [&CHANGES, &DOES, &LOOKS, &KEEPS, &WRITES]
            .into_iter()
            .flat_map(|verbs| verbs.iter())
            .any(|verb| may_become(word, verb))
}
