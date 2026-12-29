//! An answer that says it acts, acted, or cannot, against what the turn's
//! tools really did ([`Done`]).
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
//! fichier PDF »): on the default profile, Qwen3.5-9B `Q4_K_M`, asking those
//! again too took the tools bench from 94 % to 96 %, the first token still at
//! 169 ms median.
//!
//! When the second try still calls no tool, the answer stands, and one line
//! after it says that nothing was done (ADR-0192): a rule on words may take a
//! message written for someone for a claim, and the line must not take its place.

mod en;
mod fr;
mod mail;
mod own;
mod phrases;
mod refusal;
mod words;

pub(super) use mail::{MailClaim, claimed as mail_claimed};

use own::{Act, Said, said};
use words::{asks, sentences, split};

/// Thinking tokens of the second try: S1's sweet spot on Qwen3.5-9B, 96 % of
/// the tools bench right at 32 tokens against 97 % at 64, the first token at
/// 1.2 s against 1.3 s (`docs/rules/numbers.md`).
pub(super) const SECOND_TRY_THINKING_TOKENS: u32 = 32;

/// What an answer claimed that no tool did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// It said it did, does or will do something: asked again once, then
    /// followed by the line that says nothing was done (JAR-425).
    Action,
    /// It said it cannot (« Je ne peux pas… », « Je ne vois pas d'écran »):
    /// asked again once in case a tool can, and kept when none does.
    Refusal,
}

/// Which claims a step waits for before its first word goes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Watch {
    /// First try: an action or a refusal, asked again unseen.
    Any,
    /// Second try: an action, which its call would follow. It is said when no
    /// call does.
    ActionOnly,
}

/// What was done before the answer, none of it a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Done {
    /// No tool ran.
    #[default]
    Nothing,
    /// The core opened the request's files. « Le document a été modifié le 3
    /// mars » is then a fact of the file's, and « j'ai ouvert le document » is
    /// true.
    OpenedFiles,
    /// The model's tools only read: the answer also tells what they found.
    Read,
    /// A rule refused the last step, after calls that ran: « j'ai regardé
    /// tes rappels » may be true.
    Refused,
}

/// What `answer` to the user's `request` claims, if anything, when no tool ran.
/// A question and a quotation claim nothing, and an action wins over a refusal.
#[must_use]
pub fn claim(request: &str, answer: &str) -> Option<Claim> {
    claimed(answer, Done::Nothing, asks_for_words(request))
}

/// What `text` claims, as an answer in a turn that did `done`, to a request
/// for words or not (`for_words`).
pub(super) fn claimed(text: &str, done: Done, for_words: bool) -> Option<Claim> {
    if claims_an_action(text, done, for_words) {
        return Some(Claim::Action);
    }
    let refuses = done != Done::Read
        && sentences(text)
            .iter()
            .any(|sentence| !asks(sentence) && refusal::claimed(&split(sentence)));
    refuses.then_some(Claim::Refusal)
}

/// Whether `text` tells of an action the turn, which did `done`, did not do.
/// When the user asked for words (`for_words`, [`asks_for_words`]), « je
/// reporte la réunion » is theirs, not Jarvis's: only « c'est fait », or « j'ai
/// corrigé ton texte » with no text given, or what it says of a draft, still
/// tells of one.
pub(super) fn claims_an_action(text: &str, done: Done, for_words: bool) -> bool {
    let sentences = sentences(text);
    let is_told = |sentence: &String| !asks(sentence);
    let last_told = sentences.iter().rposition(is_told);
    sentences
        .iter()
        .enumerate()
        .filter(|(_, sentence)| is_told(sentence))
        .any(|(at, sentence)| {
            let words = split(sentence);
            let said = said(&words);
            // « J'ai corrigé ton texte : … » is done by the text that follows.
            let gives_a_text = Some(at) != last_told || words.contains(&":");
            let undone = |one: &Said| match one.act {
                Act::Changes | Act::Does | Act::Looks | Act::Keeps => true,
                Act::Tries => false,
                Act::Writes => !gives_a_text,
            };
            if for_words && !own::speaks_of_a_draft(&words) {
                return own::claims_as_a_whole(&words)
                    || said.iter().any(|one| one.act == Act::Writes && undone(one));
            }
            match done {
                Done::Nothing => {
                    own::claims_as_a_whole(&words)
                        || own::says_a_thing_changed(&words)
                        || said.iter().any(undone)
                }
                Done::Refused => {
                    own::claims_as_a_whole(&words)
                        || own::says_a_thing_changed(&words)
                        || said.iter().any(|one| !one.looked_at_a_thing && undone(one))
                }
                Done::OpenedFiles => {
                    own::claims_as_a_whole(&words)
                        || said.iter().any(|one| !one.looked_at_a_thing && undone(one))
                }
                // What it read may tell of changes too: only its opening says
                // what Jarvis did, and only its end what comes next.
                Done::Read => {
                    let ends = at + 1 == sentences.len() && !words.contains(&":");
                    said.iter().any(|one| {
                        (at == 0 && one.act == Act::Changes)
                            || (ends && !one.past && !one.that && one.act != Act::Keeps)
                    })
                }
            }
        })
}

/// Whether `text` tells of more than a look or a step to come, which a tool that
/// only reads may do after it: « c'est fait » and « je l'annule », not « je
/// regarde » nor « je vais ouvrir la page ». After tools that only read
/// ([`Done::Read`]), « le fichier a été modifié lundi » and « j'ai noté deux
/// rappels » tell what they found: only a change « je » made counts. So does the
/// first of a file the core opened.
pub(super) fn claims_a_change(text: &str, done: Done) -> bool {
    let found = done == Done::Read;
    sentences(text)
        .iter()
        .filter(|sentence| !asks(sentence))
        .any(|sentence| {
            let words = split(sentence);
            (!found && own::claims_as_a_whole(&words))
                || (!found && done != Done::OpenedFiles && own::says_a_thing_changed(&words))
                || said(&words).iter().any(|one| match one.act {
                    Act::Changes => true,
                    Act::Does | Act::Keeps => one.past && !found,
                    Act::Looks | Act::Tries | Act::Writes => false,
                })
        })
}

/// Whether the user's `request` asks only for words, a message for someone, a
/// translation or a story, which may say « je » for another. « Écris-le dans
/// mes notes » asks for a tool too.
pub(super) fn asks_for_words(request: &str) -> bool {
    own::asks_for_words(&split(&words::own(request)))
}

/// Whether `text`, the start of an answer, may still begin a claim that
/// `watch` waits for: « Il fait » cannot; « Je l'ai », « J'ai donc » and « Je
/// n'ai pas » may.
pub(super) fn could_begin(text: &str, watch: Watch) -> bool {
    let text = words::normalize(text);
    // « Laisse- » is the start of a word, not a mark.
    let start = text.trim_end_matches('-');
    let words = split(start);
    let cut = start.ends_with(char::is_alphanumeric);
    own::could_begin(&words, cut) || (watch == Watch::Any && refusal::could_begin(&words))
}

#[cfg(test)]
mod tests;
