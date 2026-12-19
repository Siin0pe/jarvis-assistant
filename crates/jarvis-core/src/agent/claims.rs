//! An answer that says it acts, or that it cannot, and calls no tool.
//!
//! Qwen3.5-9B without thinking knows which tool a request needs (its
//! reasoning says « Je dois appeler listen.pause ») but sometimes writes the
//! intention as text and stops: « Je vais mettre en pause l'écoute. ».
//! Nothing then happens. Such an answer is asked again once, with a short
//! thinking, which calls the tool: S1 measured 98 % of the tools bench
//! right this way, against 92 % without the second try, and the first
//! word stays at a median of 245 ms, as only 3.5 % of the requests are
//! asked again.
//!
//! It also says it cannot when a tool does it (« Je ne peux pas déplacer un
//! fichier PDF », « je n'ai pas accès aux paramètres »): on the default
//! profile, Qwen3.5-9B `Q4_K_M`, asking those again too took the tools bench
//! from 94 % to 96 %, the first token still at 169 ms median.
//!
//! A sentence that only looks like a claim (« Je vais te raconter une
//! blague ») or a true refusal costs a second try and nothing else. The
//! second try says nothing (`StepText::held`): the first answer was said
//! already, and only the tool the second one calls counts. « Je m'arrête »
//! asked again is never heard twice.
//!
//! An answer that asks the user something is never asked again: it waits for
//! the reply, and a silent second try could act on what the question asks for
//! (« Je vais te le rappeler. À quelle heure ? » would create the reminder at
//! an invented time).

use jarvis_protocol::Thinking;

/// Thinking tokens of the second try: S1's sweet spot on Qwen3.5-9B, 96 % of
/// the tools bench right at 32 tokens against 97 % at 64, the first token at
/// 1.2 s against 1.3 s (`docs/rules/numbers.md`).
pub(super) const SECOND_TRY_THINKING_TOKENS: u32 = 32;

/// The thinking to ask an answer again with, when it claimed an action,
/// asked nothing, called no tool, and nothing ran or was asked again this
/// turn; `None` otherwise. After a tool ran, « c'est noté » reports it, and a second
/// try could run it twice; with thinking on, the model already thought.
pub(super) fn second_try(text: &str, thinking: Thinking, acted_or_asked: bool) -> Option<Thinking> {
    (!acted_or_asked && thinking == Thinking::Off && claims_an_action(text) && !asks_the_user(text))
        .then_some(Thinking::Budget(SECOND_TRY_THINKING_TOKENS))
}

/// How an answer starts or goes on when it says it does something, French
/// then English, lowercase with a straight apostrophe. Taken from the
/// answers of the S1 bench that called no tool.
const CLAIMS: &[&str] = &[
    "je vais ",
    "je m'arrête",
    "je m'arrete",
    "je me tais",
    "je coupe",
    "je retiens",
    "je note",
    "je le note",
    "c'est noté",
    "j'ai noté",
    "j'ai bien noté",
    "j'ai retenu",
    "j'ai activé",
    "j'ai coupé",
    "je mets ",
    "je remplace",
    "je déplace",
    "je supprime",
    "je crée",
    "je regarde",
    "je cherche",
    "i will ",
    "i'll ",
    "noted",
    // It says it cannot, when a tool would.
    "je ne peux pas",
    "je n'ai pas accès",
    "i can't",
    "i cannot",
];

/// How an answer asks for what it misses without a question mark, lowercase.
/// Kept short: words an offer or an announcement also uses (« dis-moi quand
/// tu veux… ») would leave the action they announce undone.
const REQUESTS: &[&str] = &["dis-moi à ", "dis-moi quel", "précise-", "il me manque"];

/// Whether `text` puts a question to the user or asks them for something.
fn asks_the_user(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains('?') || REQUESTS.iter().any(|request| text.contains(request))
}

/// Whether `text` says that something is or will be done, or that it
/// cannot be.
pub(super) fn claims_an_action(text: &str) -> bool {
    let text = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'");
    CLAIMS.iter().any(|claim| text.contains(claim))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Thinking;

    use super::{SECOND_TRY_THINKING_TOKENS, claims_an_action, second_try};

    #[test]
    fn a_claim_is_asked_again_once_before_any_tool_and_only_without_thinking() {
        let claim = "Je vais mettre en pause l'écoute.";
        assert_eq!(
            second_try(claim, Thinking::Off, false),
            Some(Thinking::Budget(SECOND_TRY_THINKING_TOKENS))
        );
        assert_eq!(
            second_try(claim, Thinking::Off, true),
            None,
            "a tool ran, or asked already"
        );
        assert_eq!(second_try(claim, Thinking::Unlimited, false), None);
        assert_eq!(second_try("Il est 19 h 30.", Thinking::Off, false), None);
    }

    #[test]
    fn a_claim_that_asks_the_user_is_not_asked_again() {
        for text in [
            "Je vais te le rappeler. À quelle heure ?",
            "Je vais te le rappeler, dis-moi à quelle heure.",
            "Je ne peux pas créer le rappel sans l'heure. Précise-la.",
            "Je note. Il me manque l'heure.",
            "Je le note, dis-moi quel jour.",
        ] {
            assert_eq!(second_try(text, Thinking::Off, false), None, "{text}");
        }
    }

    #[test]
    fn an_offer_after_a_claim_is_still_asked_again() {
        let text = "Je m'arrête d'écouter. Dis-moi quand tu veux que je reprenne.";
        assert!(second_try(text, Thinking::Off, false).is_some(), "{text}");
    }

    #[test]
    fn the_answers_that_called_no_tool_in_s1_are_claims() {
        for text in [
            "Je vais mettre en pause l'écoute.",
            "Je m'arrête d'écouter. Au revoir.",
            "Je coupe ma voix et je réponds par écrit.",
            "Je retiens que tu es végétarien.",
            "J'ai bien noté ta préférence pour les réponses très courtes.",
            "C’est noté. Je vais te répondre très brièvement dorénavant.",
            "Je le note : à partir de maintenant, je t'appellerai Alex.",
            "I'll pause listening now.",
            "Je ne peux pas déplacer un fichier PDF directement avec les outils disponibles.",
            "Je n’ai pas accès aux paramètres de Jarvis.",
            "I can't see your screen.",
        ] {
            assert!(claims_an_action(text), "{text}");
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
        ] {
            assert!(!claims_an_action(text), "{text}");
        }
    }
}
