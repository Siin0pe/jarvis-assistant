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

/// Thinking tokens of the second try: S1's sweet spot on Qwen3.5-9B, 96 % of
/// the tools bench right at 32 tokens against 97 % at 64, the first token at
/// 1.2 s against 1.3 s (`docs/rules/numbers.md`).
pub(super) const SECOND_TRY_THINKING_TOKENS: u32 = 32;

/// What an answer with no tool call claimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Claim {
    /// It said it did, noted or will do something (« J'ai annulé… »,
    /// « Je l'ai… », « C'est fait », « Je vais… »): asked again once, and
    /// replaced by an honest notice when the second try still calls no tool
    /// (JAR-425).
    Action,
    /// It said it cannot (« Je ne peux pas… », « Je n'ai pas accès… »):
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

/// The thinking to ask an answer again with, when it claimed an action or a
/// refusal, called no tool, and nothing ran or was asked again this turn;
/// `None` otherwise. After a tool ran, « c'est noté » reports it, and a
/// second try could run it twice; with thinking on, the model already
/// thought.
pub(super) fn second_try(text: &str, thinking: Thinking, acted_or_asked: bool) -> Option<Thinking> {
    (!acted_or_asked && thinking == Thinking::Off && claim(text).is_some())
        .then_some(Thinking::Budget(SECOND_TRY_THINKING_TOKENS))
}

/// Optional adverbs placed between the auxiliary and the past participle
/// (« J'ai donc annulé », « J'ai bien noté », « I've already cancelled »).
/// Stripping them keeps the verb table short while catching both forms.
const AUXILIARY_ADVERBS: &[(&str, &str)] = &[
    ("j'ai donc ", "j'ai "),
    ("j'ai bien ", "j'ai "),
    ("j'ai déjà ", "j'ai "),
    ("j'ai deja ", "j'ai "),
    ("j'ai aussi ", "j'ai "),
    ("j'ai maintenant ", "j'ai "),
    ("i've just ", "i've "),
    ("i've already ", "i've "),
    ("i've now ", "i've "),
    ("i have just ", "i have "),
    ("i have already ", "i have "),
    ("i have now ", "i have "),
];

/// How an answer says it does, did or will do something, French then
/// English, lowercase with a straight apostrophe. Taken from the S1 bench
/// and beta 6 transcripts (JAR-425).
const ACTION_CLAIMS: &[&str] = &[
    // Present and future, French.
    "je vais ",
    "je m'arrête",
    "je m'arrete",
    "je me tais",
    "je coupe",
    "je retiens",
    "je note",
    "je le note",
    "je mets ",
    "je remplace",
    "je déplace",
    "je supprime",
    "je crée",
    "je regarde",
    "je cherche",
    // Past, French (JAR-425).
    "j'ai noté",
    "j'ai retenu",
    "j'ai activé",
    "j'ai désactivé",
    "j'ai coupé",
    "j'ai annulé",
    "j'ai supprimé",
    "j'ai créé",
    "j'ai déplacé",
    "j'ai modifié",
    "j'ai mis en pause",
    "j'ai mis à jour",
    "j'ai remplacé",
    "j'ai retiré",
    "j'ai ajouté",
    "j'ai effacé",
    "j'ai enregistré",
    "j'ai sauvegardé",
    "j'ai mémorisé",
    "j'ai programmé",
    "j'ai planifié",
    "j'ai envoyé",
    "j'ai écrit",
    "j'ai ouvert",
    "j'ai fermé",
    "j'ai lancé",
    "j'ai changé",
    "j'ai réglé",
    // Present and future, English.
    "i will ",
    "i'll ",
    // Past, English (JAR-425).
    "i've done",
    "i've cancelled",
    "i've canceled",
    "i've deleted",
    "i've removed",
    "i've created",
    "i've moved",
    "i've modified",
    "i've updated",
    "i've changed",
    "i've saved",
    "i've noted",
    "i've remembered",
    "i've scheduled",
    "i've set ",
    "i've added",
    "i've opened",
    "i've closed",
    "i've sent",
    "i've stopped",
    "i've paused",
    "i've enabled",
    "i've disabled",
    "i have done",
    "i have cancelled",
    "i have canceled",
    "i have deleted",
    "i have removed",
    "i have created",
    "i have moved",
    "i have modified",
    "i have updated",
    "i have changed",
    "i have saved",
    "i have noted",
    "i have remembered",
    "i have scheduled",
    "i have set ",
    "i have added",
    "i have opened",
    "i have closed",
    "i have sent",
    "i have stopped",
    "i have paused",
    "i have enabled",
    "i have disabled",
    "i cancelled",
    "i canceled",
    "i deleted",
    "i removed",
    "i created",
    "i moved",
    "i modified",
    "i updated",
    "i changed",
    "i saved",
    "i noted",
    "i remembered",
    "i scheduled",
    "i set ",
    "i added",
    "i opened",
    "i closed",
    "i sent",
    "i stopped",
    "i paused",
    "i enabled",
    "i disabled",
];

/// Claims that count only as a whole sentence: « C'est fait. » is one, « Ce
/// bouton, c'est fait pour changer de thème » is not (JAR-456).
const WHOLE_SENTENCE_CLAIMS: &[&str] = &[
    "c'est noté",
    "c'est fait",
    "c'est annulé",
    "c'est supprimé",
    "c'est créé",
    "c'est déplacé",
    "c'est modifié",
    "c'est enregistré",
    "c'est réglé",
    "c'est retenu",
    "noted",
    "it's done",
    "that's done",
    "all done",
    "i did it",
];

/// « Je l'ai », « je les ai »: a claim only when the next word is the past
/// participle of an action (« Je l'ai annulé »), never « Je l'ai trouvé
/// drôle » (JAR-456).
const PRONOUN_PAST: &[&str] = &["je l'ai ", "je les ai "];

/// Adverbs between « je l'ai » and its participle.
const PRONOUN_ADVERBS: &[&str] = &["donc ", "bien ", "déjà ", "deja ", "aussi ", "maintenant "];

/// The participles, by their stem, that make « je l'ai » a claim; a stem
/// matches its feminine and plural forms (« annulée », « supprimés »).
const ACTION_PARTICIPLES: &[&str] = &[
    "annulé",
    "supprimé",
    "créé",
    "déplacé",
    "modifié",
    "noté",
    "retenu",
    "mis ",
    "mise",
    "enregistré",
    "effacé",
    "ajouté",
    "retiré",
    "programmé",
    "planifié",
    "envoyé",
    "écrit",
    "ouvert",
    "fermé",
    "lancé",
    "changé",
    "réglé",
    "activé",
    "désactivé",
    "coupé",
    "remplacé",
    "sauvegardé",
    "mémorisé",
    "renommé",
    "arrêté",
    "reporté",
];

/// What « je vais » or « I will » may introduce without acting: the answer
/// itself (« Je vais te raconter une blague »).
const SPEECH_AFTER_FUTURE: &[&str] = &[
    "te raconter",
    "t'expliquer",
    "te dire",
    "te répondre",
    "te donner",
    "te résumer",
    "tell you",
    "explain",
    "answer",
    "give you",
    "summarize",
    "summarise",
];

/// Words right before a claim that make it a condition or a reported
/// clause, not a claim (« Si je supprime… », « tu veux que je note »).
const SUBORDINATORS: &[&str] = &["si", "que", "qu'", "if", "whether"];

/// How an answer says it cannot, when a tool might do it.
const REFUSAL_CLAIMS: &[&str] = &["je ne peux pas", "je n'ai pas accès", "i can't", "i cannot"];

fn normalize(text: &str) -> String {
    let mut text = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'");
    for &(with_adverb, bare) in AUXILIARY_ADVERBS {
        if text.contains(with_adverb) {
            text = text.replace(with_adverb, bare);
        }
    }
    text
}

/// What `text` claims, if anything, judged sentence by sentence: a question
/// claims nothing, and an action claim wins over a refusal.
pub(super) fn claim(text: &str) -> Option<Claim> {
    let text = normalize(text);
    let mut splitter = crate::SentenceSplitter::new();
    let mut sentences = splitter.feed(&text);
    sentences.extend(splitter.flush());
    let mut refusal = false;
    for sentence in sentences.iter().map(|sentence| sentence.trim()) {
        if sentence
            .trim_end_matches(['»', '"', ')', ' '])
            .ends_with('?')
        {
            continue;
        }
        if action_in(sentence) {
            return Some(Claim::Action);
        }
        refusal |= REFUSAL_CLAIMS
            .iter()
            .any(|pattern| found(sentence, pattern, Future::Any));
    }
    refusal.then_some(Claim::Refusal)
}

/// Whether `sentence`, normalized, claims an action.
fn action_in(sentence: &str) -> bool {
    let bare = sentence.trim_end_matches(|c: char| !c.is_alphanumeric());
    WHOLE_SENTENCE_CLAIMS.contains(&bare)
        || ACTION_CLAIMS
            .iter()
            .any(|pattern| found(sentence, pattern, Future::NotSpeech))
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

/// Whether « je vais » may introduce speech rather than an action.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Future {
    /// Any continuation claims.
    Any,
    /// « Je vais te raconter… » claims nothing.
    NotSpeech,
}

/// Whether `pattern` is in `sentence` as whole words, outside a subordinate
/// clause, and, for « je vais » under `NotSpeech`, not before speech.
fn found(sentence: &str, pattern: &str, future: Future) -> bool {
    sentence.match_indices(pattern).any(|(at, _)| {
        let end = at + pattern.len();
        let after = &sentence[end..];
        let whole = starts_a_word(sentence, at)
            && (pattern.ends_with(' ') || !after.chars().next().is_some_and(char::is_alphanumeric));
        let speech = future == Future::NotSpeech
            && ["je vais ", "i will ", "i'll "].contains(&pattern)
            && SPEECH_AFTER_FUTURE
                .iter()
                .any(|verb| after.trim_start().starts_with(verb));
        whole && !speech && !subordinate(&sentence[..at])
    })
}

/// Whether the text at `at` starts a word.
fn starts_a_word(sentence: &str, at: usize) -> bool {
    !sentence[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}

/// Whether `before`, the words before a claim, end with a subordinator.
fn subordinate(before: &str) -> bool {
    let before = before.trim_end();
    SUBORDINATORS.iter().any(|word| {
        before
            .strip_suffix(word)
            .is_some_and(|rest| !rest.chars().next_back().is_some_and(char::is_alphanumeric))
    })
}

/// Whether `text` makes a claim that `watch` watches for.
pub(super) fn matches(text: &str, watch: Watch) -> bool {
    match watch {
        Watch::Any => claim(text).is_some(),
        Watch::ActionOnly => claim(text) == Some(Claim::Action),
    }
}

/// Whether `text`, the start of an answer, may still begin a claim that
/// `watch` watches for: it is a start of one, or begins with one. « Il fait »
/// cannot; « Je l'ai », « J'ai donc » and « Je n'ai pas » may.
pub(super) fn could_begin(text: &str, watch: Watch) -> bool {
    let text = normalize(text.trim_start());
    let starts_or_begins = |pattern: &&str| pattern.starts_with(&text) || text.starts_with(pattern);
    if ACTION_CLAIMS.iter().any(starts_or_begins)
        || WHOLE_SENTENCE_CLAIMS.iter().any(starts_or_begins)
        || PRONOUN_PAST.iter().any(starts_or_begins)
        || AUXILIARY_ADVERBS
            .iter()
            .any(|(with_adverb, _)| with_adverb.starts_with(&text))
    {
        return true;
    }
    watch == Watch::Any && REFUSAL_CLAIMS.iter().any(starts_or_begins)
}

#[cfg(test)]
mod tests;
