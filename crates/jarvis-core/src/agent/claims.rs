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
    "je l'ai ",
    "je les ai ",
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
    "j'ai mis ",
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
    "noted",
    // Past, English (JAR-425).
    "it's done",
    "that's done",
    "all done",
    "i did it",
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

/// What `text` claims, if anything: an action claim wins over a refusal when
/// both appear in the same sentence.
pub(super) fn claim(text: &str) -> Option<Claim> {
    let text = normalize(text);
    if ACTION_CLAIMS.iter().any(|pattern| text.contains(pattern)) {
        Some(Claim::Action)
    } else if REFUSAL_CLAIMS.iter().any(|pattern| text.contains(pattern)) {
        Some(Claim::Refusal)
    } else {
        None
    }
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
        || AUXILIARY_ADVERBS
            .iter()
            .any(|(with_adverb, _)| with_adverb.starts_with(&text))
    {
        return true;
    }
    watch == Watch::Any && REFUSAL_CLAIMS.iter().any(starts_or_begins)
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Thinking;

    use super::{Claim, SECOND_TRY_THINKING_TOKENS, Watch, claim, could_begin, second_try};

    #[test]
    fn a_claim_is_asked_again_once_before_any_tool_and_only_without_thinking() {
        let answer = "Je vais mettre en pause l'écoute.";
        assert_eq!(
            second_try(answer, Thinking::Off, false),
            Some(Thinking::Budget(SECOND_TRY_THINKING_TOKENS))
        );
        assert_eq!(
            second_try(answer, Thinking::Off, true),
            None,
            "a tool ran, or asked already"
        );
        assert_eq!(second_try(answer, Thinking::Unlimited, false), None);
        assert_eq!(second_try("Il est 19 h 30.", Thinking::Off, false), None);
    }

    #[test]
    fn the_answers_that_called_no_tool_in_s1_and_beta_are_classified() {
        for text in [
            "Je vais mettre en pause l'écoute.",
            "Je m'arrête d'écouter. Au revoir.",
            "Je coupe ma voix et je réponds par écrit.",
            "Je retiens que tu es végétarien.",
            "J'ai bien noté ta préférence pour les réponses très courtes.",
            "C’est noté. Je vais te répondre très brièvement dorénavant.",
            "Je le note : à partir de maintenant, je t'appellerai Alex.",
            "I'll pause listening now.",
            // Past-tense claims from JAR-425, French and English.
            "Je l'ai donc annulé.",
            "J'ai donc annulé le rendez-vous pour dimanche.",
            "J'ai supprimé le rappel.",
            "J'ai créé le dossier sur ton bureau.",
            "J'ai déplacé le fichier.",
            "J'ai modifié l'heure du rappel.",
            "C'est fait.",
            "Je vais me souvenir de cette préférence.",
            "I cancelled the reminder.",
            "I've already deleted that file.",
            "I have moved the note.",
            "It's done.",
        ] {
            assert_eq!(claim(text), Some(Claim::Action), "{text}");
        }
        for text in [
            "Je ne peux pas déplacer un fichier PDF directement avec les outils disponibles.",
            "Je n’ai pas accès aux paramètres de Jarvis.",
            "I can't see your screen.",
            "I cannot open that application.",
        ] {
            assert_eq!(claim(text), Some(Claim::Refusal), "{text}");
        }
    }

    #[test]
    fn an_answer_that_says_no_action_is_no_claim() {
        for text in [
            "Il est 19 h 30.",
            "17 fois 23 font 391.",
            "Bonne nuit se dit « buenas noches » en espagnol.",
            "Un trou noir est une région où la gravité retient même la lumière.",
            "It is half past seven.",
            "J'ai une question pour toi.",
            "Quel rappel veux-tu que j'annule ?",
            "I have a question for you.",
        ] {
            assert_eq!(claim(text), None, "{text}");
        }
    }

    #[test]
    fn past_tense_with_adverb_waits_for_its_verb_and_releases_neutral_answers() {
        for partial in [
            "J'ai",
            "J'ai ",
            "J'ai don",
            "J'ai donc",
            "J'ai donc ",
            "J'ai donc ann",
        ] {
            assert!(could_begin(partial, Watch::Any), "{partial}");
            assert!(could_begin(partial, Watch::ActionOnly), "{partial}");
        }
        assert!(!could_begin("J'ai une", Watch::Any));
        assert!(!could_begin("J'ai donc une", Watch::Any));
        // On the second try, a refusal is not held back.
        assert!(could_begin("Je ne", Watch::Any));
        assert!(!could_begin("Je ne", Watch::ActionOnly));
    }
}
