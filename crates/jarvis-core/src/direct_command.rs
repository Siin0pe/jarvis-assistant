//! Direct commands: short utterances that the core handles itself instead of
//! sending them to the model, in French and English, on fixed word
//! families. Only an utterance that is nothing but the
//! command counts: « stop, en fait cherche-moi… » is a request for the model.
//! « stop » said several times, or with its other phrases (« stop, stop »,
//! « stop, arrête »), is still a stop: it is never a request. A « oui » is read
//! the same way (« ouais, vas-y »), and with the verb of the step it accepts
//! (« euh, oui, annule »).

use std::sync::LazyLock;

use caseless::Caseless;
use jarvis_protocol::spoken_name::is_spoken_name;
use jarvis_protocol::{PermissionReason, PlannedCall, ToolPlan};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

mod companions;
mod refusal;
mod step_verb;

pub(crate) use refusal::Refusal;
pub use step_verb::StepVerb;

/// A command recognized in an utterance by [`DirectCommand::recognize`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectCommand {
    /// « stop », « arrête-toi », « tais-toi », « chut », « shut up »: stop
    /// the voice and the running turn (EF-05), with no word said after.
    /// The follow-up window and the session stay open.
    Interrupt,
    /// « merci », « c'est bon », « thanks »: close the follow-up window; the
    /// conversation stays open.
    CloseFollowUp,
    /// « pause », « arrête de m'écouter », « laisse-moi tranquille »: pause
    /// listening and keep the session (EF-26). The HUD's `listen.pause` and
    /// `conversation.suspend` pause listening too.
    Pause,
    /// « arrête d'écouter », « au revoir », « goodbye »: stop listening and
    /// close the session (EF-27).
    EndSession,
    /// « répète »: say the last answer again.
    Repeat,
    /// « plus court »: ask for a shorter answer.
    Shorter,
    /// « oui », « ouais », « vas-y », « je confirme »: accept the pending card.
    Yes,
    /// « oui, supprime-le », « oui, annule »: accept the pending card when all it
    /// asks is that step (ADR-0157); any other card is not answered.
    ConfirmStep(StepVerb),
    /// « non »: refuse the pending card.
    No,
    /// « nouvelle conversation », « on recommence »: close the session, which
    /// stays in the history, and go on listening.
    NewConversation,
    /// « coupe ta voix », « réponds par écrit »: answer in text only, as
    /// `voice.output` off (EF-14).
    MuteVoice,
    /// « reparle », « remets ta voix »: speak the answers again, as
    /// `voice.output` on.
    UnmuteVoice,
    /// « oui, relance-le »: turn on again the plugin whose notice asks for
    /// it.
    Relaunch,
    /// « es-tu là ? », « tu es là ? »: say that Jarvis is there.
    Presence,
}

/// Each command's phrases, French then English. Both languages are checked
/// whatever the transcript's language: speech recognition may tag a short
/// word with the wrong one. A phrase belongs to one command only. Keep the
/// list short: anything else goes to the model.
const PHRASES: &[(DirectCommand, &[&str])] = &[
    (
        DirectCommand::Interrupt,
        &[
            "stop",
            "stoppe",
            "stopp",
            "stop toi",
            "stoppe-toi",
            "tais-toi",
            "taisez-vous",
            "chut",
            "attends",
            "arrête",
            "arrête-toi",
            "arrêtes",
            "arrêtes-toi",
            "arrêtez",
            "arrêtez-vous",
            "silence",
            "ça suffit",
            "wait",
            "stop it",
            "stop talking",
            "shut up",
            "be quiet",
            "quiet",
            "hush",
            "shush",
            "enough",
            "that's enough",
        ],
    ),
    (
        DirectCommand::CloseFollowUp,
        &[
            "merci",
            "c'est bon",
            "c'est tout",
            "laisse tomber",
            "thanks",
            "thank you",
            "that's all",
            "never mind",
        ],
    ),
    // The requests to stop listening or answering, said alone.
    (
        DirectCommand::Pause,
        &[
            "pause",
            // Sounds the same as « pause » in French. Added for that:
            // no transcript kept here shows the recognizer writing it.
            "pose",
            "arrête de m'écouter",
            "stop listening to me",
            "arrête de me répondre",
            "arrête de répondre",
            "ne me réponds plus",
            "ne réponds plus",
            "stop answering",
            "stop answering me",
            "stop responding",
            "laisse-moi tranquille",
            "laisse-moi tranquille un moment",
            "laisse-moi tranquille s'il te plaît",
            "mets-toi en pause",
            "tais-toi un moment",
            "leave me alone",
            "leave me alone for a while",
        ],
    ),
    (
        DirectCommand::EndSession,
        &["arrête d'écouter", "au revoir", "stop listening", "goodbye"],
    ),
    (DirectCommand::Repeat, &["répète", "repeat"]),
    (DirectCommand::Shorter, &["plus court", "shorter"]),
    // Not « d'accord » nor « ok »: with no card open they are for the model
    // or for someone else in the room (`over_a_card`).
    (
        DirectCommand::Yes,
        &[
            "oui",
            "ouais",
            "ouai",
            "ouaip",
            "ouii",
            "mais oui",
            "que oui",
            "vas-y",
            "vasy",
            "allez-y",
            "fais-le",
            "je confirme",
            "confirme",
            "yes",
            "yeah",
            "yep",
            "yup",
            "yea",
            "go ahead",
            "do it",
            "i confirm",
            "confirm",
        ],
    ),
    (DirectCommand::No, &["non", "nan", "no", "nope", "nah"]),
    (
        DirectCommand::NewConversation,
        &[
            "nouvelle conversation",
            "on recommence",
            "new conversation",
            "start over",
        ],
    ),
    (
        DirectCommand::MuteVoice,
        &[
            "réponds par écrit",
            "coupe ta voix",
            "tais-toi pour de bon",
            "text only",
            "mute your voice",
        ],
    ),
    (
        DirectCommand::UnmuteVoice,
        &["reparle", "remets ta voix", "speak again", "voice on"],
    ),
    (
        DirectCommand::Relaunch,
        &[
            "oui relance-le",
            "relance-le",
            "yes restart it",
            "restart it",
        ],
    ),
    (
        DirectCommand::Presence,
        &["es-tu là", "tu es là", "are you there"],
    ),
];

/// The words of each phrase of [`PHRASES`] and its command, split once.
static SPLIT_PHRASES: LazyLock<Vec<(Vec<String>, DirectCommand)>> = LazyLock::new(|| {
    PHRASES
        .iter()
        .flat_map(|(command, phrases)| phrases.iter().map(|phrase| (words(phrase), *command)))
        .collect()
});

/// [`companions::YES`], split once.
static YES_COMPANIONS: LazyLock<Vec<Vec<String>>> =
    LazyLock::new(|| companions::YES.iter().map(|phrase| words(phrase)).collect());

/// [`refusal::AGREES`], split once.
static AGREES: LazyLock<Vec<Vec<String>>> =
    LazyLock::new(|| refusal::AGREES.iter().map(|phrase| words(phrase)).collect());

/// [`companions::NO`], split once.
static NO_COMPANIONS: LazyLock<Vec<Vec<String>>> =
    LazyLock::new(|| companions::NO.iter().map(|phrase| words(phrase)).collect());

/// The sounds of someone who hesitates, which change no command: « euh,
/// oui ». « ah » and « oh » are not here: « ah oui ? » is no « oui ».
const HESITATIONS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "hm", "mmh", "mh", "mm", "uh", "um", "bah", "ben",
];

impl DirectCommand {
    /// The command `text` asks for, or `None` when it is anything else, to
    /// be sent to the model.
    ///
    /// Case, accents, punctuation, hyphens, typographic apostrophes and the
    /// assistant's name at the start or the end do not count. Phrases of
    /// [`DirectCommand::Interrupt`] said one after the other, the name
    /// between them or not, are one interrupt; so are those of
    /// [`DirectCommand::Yes`] one « oui », and one
    /// [`DirectCommand::ConfirmStep`] with a step's verb among them. The
    /// sounds of someone who hesitates (« euh ») do not count either.
    ///
    /// # Example
    ///
    /// ```
    /// use jarvis_core::DirectCommand;
    ///
    /// assert_eq!(DirectCommand::recognize("Jarvis, pause !"), Some(DirectCommand::Pause));
    /// assert_eq!(DirectCommand::recognize("C’est bon, merci."), None);
    /// assert_eq!(DirectCommand::recognize("Stop le minuteur."), None);
    /// assert_eq!(DirectCommand::recognize("Stop, stop !"), Some(DirectCommand::Interrupt));
    /// assert_eq!(DirectCommand::recognize("Ouais, vas-y."), Some(DirectCommand::Yes));
    /// ```
    #[must_use]
    pub fn recognize(text: &str) -> Option<Self> {
        let said = without_hesitations(text);
        let said = without_name(&said);
        if said.is_empty() {
            return None;
        }
        SPLIT_PHRASES
            .iter()
            .find(|(phrase, _)| said == phrase.as_slice())
            .map(|(_, command)| *command)
            .or_else(|| in_a_row(said))
    }

    /// What `text` accepts when a card is open, in words that are no command
    /// without one: « d'accord », « ok », « supprime-le ». `None` for
    /// anything else, a reserve (« d'accord, attends ») included.
    ///
    /// « annule » alone is never here: it may as well refuse the card.
    #[must_use]
    pub(crate) fn over_a_card(text: &str) -> Option<Self> {
        let said = without_hesitations(text);
        let politely = &*YES_COMPANIONS;
        if only(&said, politely) {
            // « Ok Jarvis » calls him, as « Hey Jarvis » does: a request
            // comes next.
            let calls = said.iter().any(|word| is_spoken_name(word));
            let agrees = |phrase: &Vec<String>| {
                said.windows(phrase.len()).any(|at| at == phrase)
                    && !(calls && matches!(phrase.as_slice(), [ok] if ok.starts_with("ok")))
            };
            return AGREES.iter().any(agrees).then_some(Self::Yes);
        }
        step_verb::PHRASES
            .iter()
            .filter(|verb| verb.verb != StepVerb::Cancel)
            .find(|verb| only(&said, politely.iter().chain(&verb.beside)))
            .map(|verb| Self::ConfirmStep(verb.verb))
    }
}

/// The command `said` asks for with several phrases one after the other:
/// « stop, arrête », « ouais, vas-y », « oui, annule ».
fn in_a_row(said: &[String]) -> Option<DirectCommand> {
    use DirectCommand::{ConfirmStep, Interrupt, Yes};
    let of = |wanted: DirectCommand| {
        SPLIT_PHRASES
            .iter()
            .filter(move |(_, command)| *command == wanted)
            .map(|(phrase, _)| phrase)
    };
    if only(said, of(Interrupt)) {
        return Some(Interrupt);
    }
    let politely = &*YES_COMPANIONS;
    if only(said, of(Yes).chain(politely)) && !only(said, politely) {
        return Some(Yes);
    }
    step_verb::PHRASES
        .iter()
        .find(|verb| {
            let companions = || politely.iter().chain(&verb.beside);
            only(said, of(Yes).chain(&verb.alone).chain(companions())) && !only(said, companions())
        })
        .map(|verb| ConfirmStep(verb.verb))
}

/// Whether `said` is nothing but `phrases` and the assistant's name, in any
/// order: « stop, stop », « stop, arrête », « tais-toi, Jarvis, tais-toi ».
fn only<'a>(said: &[String], phrases: impl IntoIterator<Item = &'a Vec<String>>) -> bool {
    let phrases: Vec<&[String]> = phrases.into_iter().map(Vec::as_slice).collect();
    // `ends[i]`: the first `i` words are such phrases.
    let mut ends = vec![false; said.len() + 1];
    if let Some(start) = ends.first_mut() {
        *start = true;
    }
    for start in 0..said.len() {
        if !ends.get(start).copied().unwrap_or(false) {
            continue;
        }
        let rest = said.get(start..).unwrap_or_default();
        let lengths = phrases
            .iter()
            .filter(|phrase| rest.starts_with(phrase))
            .map(|phrase| phrase.len())
            .chain(rest.first().filter(|word| is_spoken_name(word)).map(|_| 1));
        for length in lengths {
            if let Some(end) = ends.get_mut(start + length) {
                *end = true;
            }
        }
    }
    ends.last().copied().unwrap_or(false)
}

/// The words of `text`, case folded and without accents (« arrete » is
/// « arrête »: a transcript may drop them): letters, digits and apostrophes
/// inside a word (« c'est »), any apostrophe written `'`. Everything else,
/// hyphens included (« arrête-toi », « arrête toi »), separates words.
///
/// The folding is the Unicode canonical caseless match (`caseless` for the
/// case, `unicode-normalization` for NFD), then without combining marks.
pub(crate) fn words(text: &str) -> Vec<String> {
    let folded: String = text
        .nfd()
        .default_case_fold()
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric() && !is_apostrophe(c))
        .map(|word| word.trim_matches(is_apostrophe))
        .filter(|word| !word.is_empty())
        .map(|word| word.replace(is_apostrophe, "'"))
        .collect()
}

/// The [`words`] of `text` without [`HESITATIONS`].
pub(crate) fn without_hesitations(text: &str) -> Vec<String> {
    let mut said = words(text);
    said.retain(|word| !HESITATIONS.contains(&word.as_str()));
    said
}

/// The phrases of `said`, folded words, that accept a card, in order, the
/// longest first where several start: « oui » and « vas-y » in « euh, oui,
/// vas-y », « oui » and « supprime-le » in « oui, supprime-le », « d'accord »
/// in any. Words that only go with them (« bien sûr », « merci ») are none.
pub(crate) fn accepting(mut said: &[String]) -> Vec<&[String]> {
    let mut found = Vec::new();
    while !said.is_empty() {
        let longest = SPLIT_PHRASES
            .iter()
            .filter(|(_, command)| *command == DirectCommand::Yes)
            .map(|(phrase, _)| phrase)
            .chain(&*AGREES)
            .chain(
                step_verb::PHRASES
                    .iter()
                    .flat_map(|verb| verb.alone.iter().chain(&verb.beside)),
            )
            .filter(|phrase| said.starts_with(phrase))
            .map(Vec::len)
            .max();
        let (phrase, rest) = said.split_at(longest.unwrap_or(1));
        if longest.is_some() {
            found.push(phrase);
        }
        said = rest;
    }
    found
}

/// The apostrophes a transcript may write: straight, typographic (U+2019),
/// opening quote (U+2018) and modifier letter (U+02BC).
fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '\u{2bc}')
}

/// `words` without the assistant's name at the start and at the end, said
/// once or more: the wake word may stay in a transcript that names Jarvis
/// again (« Jarvis… Jarvis, stop »), in any of its spellings (« Jarvisse »).
pub(crate) fn without_name(mut words: &[String]) -> &[String] {
    while let [first, rest @ ..] = words
        && is_spoken_name(first)
    {
        words = rest;
    }
    while let [rest @ .., last] = words
        && is_spoken_name(last)
    {
        words = rest;
    }
    words
}

/// The words a refusal is made of, split once.
struct RefusalParts {
    plain: Vec<Vec<String>>,
    cancel: Vec<Vec<String>>,
    unsure: Vec<Vec<String>>,
    neutral: Vec<Vec<String>>,
    /// « ouais non »: a « oui » taken back by what follows.
    yes: Vec<Vec<String>>,
}

static REFUSAL_PARTS: LazyLock<RefusalParts> = LazyLock::new(|| {
    let of = |wanted: DirectCommand| {
        SPLIT_PHRASES
            .iter()
            .filter(move |(_, command)| *command == wanted)
            .map(|(phrase, _)| phrase.clone())
    };
    let split = |phrases: &'static [&'static str]| phrases.iter().map(|phrase| words(phrase));
    RefusalParts {
        plain: split(refusal::REFUSES)
            .chain(of(DirectCommand::No))
            .chain(step_verb::negated())
            .collect(),
        cancel: step_verb::said_alone(StepVerb::Cancel),
        unsure: AGREES.clone(),
        neutral: split(refusal::NEUTRAL)
            .chain(NO_COMPANIONS.iter().cloned())
            .collect(),
        yes: of(DirectCommand::Yes).collect(),
    }
});

impl Refusal {
    /// The refusal `text` is, said while a card is open; `None` for anything
    /// else: a request, « oui, annule » or « stop ».
    ///
    /// The last word counts: « ouais non laisse » refuses, « non, oui,
    /// vas-y » does not.
    pub(crate) fn recognize(text: &str) -> Option<Self> {
        match DirectCommand::recognize(text) {
            None | Some(DirectCommand::No | DirectCommand::CloseFollowUp) => {}
            Some(_) => return None,
        }
        let said = without_hesitations(text);
        let parts = &*REFUSAL_PARTS;
        let unsure = |word: &Vec<String>| said.windows(word.len()).any(|at| at == word);
        if parts.unsure.iter().any(unsure) && only(&said, parts.unsure.iter().chain(&parts.neutral))
        {
            return Some(Self::Unsure);
        }
        let any = parts.plain.iter().chain(&parts.cancel);
        if !only(&said, any.chain(&parts.neutral).chain(&parts.yes)) {
            // Over the card that asks for that step, it decides nothing.
            return step_verb::PHRASES
                .iter()
                .find(|verb| only(&said, verb.beside.iter().chain(&parts.neutral)))
                .map(|verb| Self::Verb(verb.verb));
        }
        // One of `refusals`, with nothing after it but neutral words.
        let ends_with = |refusals: &[Vec<String>]| {
            (0..said.len()).any(|start| {
                let rest = said.get(start..).unwrap_or_default();
                refusals
                    .iter()
                    .filter_map(|refusal| rest.strip_prefix(refusal.as_slice()))
                    .any(|after| only(after, &parts.neutral))
            })
        };
        if ends_with(&parts.plain) {
            Some(Self::Plain)
        } else {
            ends_with(&parts.cancel).then_some(Self::Verb(StepVerb::Cancel))
        }
    }
}

/// Whether every step `plan` asks for does what `verb` says, and there is
/// one: its question starts with that verb (« Annuler un rappel »), or it
/// deletes, whatever its question says.
pub(crate) fn only_does(plan: &ToolPlan, verb: StepVerb) -> bool {
    let does = |planned: &PlannedCall| {
        let deletes = planned.reason.is_some_and(PermissionReason::deletes);
        let question = planned.call.summary.as_ref().unwrap_or(&planned.summary);
        (verb == StepVerb::Delete && deletes)
            || words(question)
                .first()
                .is_some_and(|word| verb.starts(word))
    };
    plan.asks_validation()
        && plan
            .calls
            .iter()
            .filter(|planned| planned.needs_validation)
            .all(does)
}

#[cfg(test)]
mod tests;
