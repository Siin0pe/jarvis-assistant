//! Answers streamed as the model writes them: a few characters per
//! `turn.delta`, as llama-server's tokens arrive (JAR-143).

use crate::event::{Event, EventEnvelope};
use crate::shortcut::{ShortcutAction, ShortcutState, ShortcutStatus};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState};

use super::script::Script;

/// Time between two deltas: about 22 tokens a second, the model's pace on
/// a mid-range GPU.
const DELTA_GAP_MS: u64 = 45;

/// The mockup's answer (`01-plein-ecran.png`).
const MOCKUP_ANSWER: &str = "Deux tests d'intégration échouent, tous deux sur le délai de connexion à la base. Je relance avec 20 secondes de délai ?";

/// The global shortcuts, as the shell publishes them at start: the default
/// keys, the pause refused by another application.
fn shortcuts() -> Event {
    let status = |action, keys: &str, state| ShortcutStatus {
        action,
        keys: keys.into(),
        state,
    };
    Event::ShortcutsState {
        shortcuts: vec![
            status(ShortcutAction::Wake, "Control+Space", ShortcutState::Active),
            status(
                ShortcutAction::Pause,
                "Control+Shift+KeyP",
                ShortcutState::Refused,
            ),
            status(
                ShortcutAction::Stop,
                "Control+Shift+KeyS",
                ShortcutState::Active,
            ),
        ],
    }
}

/// Cuts `text` the way a tokenizer would: each word with the space before
/// it, a word past six characters in two pieces.
fn tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut word = String::new();
    let flush = |word: &mut String, tokens: &mut Vec<String>| {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() > 6 {
            let half = chars.len() / 2;
            tokens.push(chars[..half].iter().collect());
            tokens.push(chars[half..].iter().collect());
        } else if !chars.is_empty() {
            tokens.push(word.clone());
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_whitespace() && !word.trim().is_empty() {
            flush(&mut word, &mut tokens);
        }
        word.push(c);
    }
    flush(&mut word, &mut tokens);
    tokens
}

/// Adds `text` as deltas, `first_ms` after the last event then one every
/// [`DELTA_GAP_MS`].
fn stream(mut script: Script, first_ms: u64, text: &str) -> Script {
    for (i, token) in tokens(text).into_iter().enumerate() {
        let gap = if i == 0 { first_ms } else { DELTA_GAP_MS };
        script = script.after(gap, Event::TurnDelta { text: token });
    }
    script
}

fn done(total_ms: u32) -> Event {
    Event::TurnEnded {
        status: TurnStatus::Done,
        latency: LatencyStats {
            first_token_ms: Some(900),
            first_word_ms: Some(1_300),
            total_ms,
        },
        error: None,
    }
}

/// The mockup's spoken request and its answer, written word by word.
#[must_use]
pub fn answer_stream() -> Vec<EventEnvelope> {
    let script = Script::new(Some("turn-6"))
        .after(0, shortcuts())
        .after(
            0,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .after(
            400,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Cherche les derniers résultats du build et résume-moi les erreurs."
                        .into(),
                    lang: Lang::Fr,
                },
            },
        );
    stream(script, 900, MOCKUP_ANSWER)
        .after(1_500, done(4_100))
        .done()
}

/// A long answer, with the Markdown a model writes: more lines than the
/// answer's place holds.
#[must_use]
pub fn long_answer() -> Vec<EventEnvelope> {
    let answer = "Voici les erreurs du build :\n\n\
        - **test_db_connect** : délai dépassé après 5 secondes.\n\
        - **test_db_pool** : même délai, sur la deuxième connexion.\n\n\
        Les deux viennent de `db.connect`, qui attend la base sans relancer. \
        La base démarre en 8 secondes sur le runner, plus que le délai des tests. \
        Je propose de passer le délai à 20 secondes et de relancer la suite.";
    let script = Script::new(Some("turn-7")).after(0, shortcuts()).after(
        300,
        Event::TurnStarted {
            input: UserInput::Text {
                text: "Détaille les erreurs du build".into(),
            },
        },
    );
    stream(script, 900, answer).after(400, done(5_000)).done()
}

/// A typed request whose answer the user stops with « Arrêter ».
#[must_use]
pub fn typed_stop() -> Vec<EventEnvelope> {
    let script = Script::new(Some("turn-8")).after(0, shortcuts()).after(
        3_000,
        Event::TurnStarted {
            input: UserInput::Text {
                text: "Résume la réunion de lundi".into(),
            },
        },
    );
    stream(
        script,
        700,
        "La réunion de lundi a fixé la date du lancement au 14 et confié les tests",
    )
    .after(
        200,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            latency: LatencyStats {
                first_token_ms: Some(700),
                first_word_ms: None,
                total_ms: 1_530,
            },
            error: None,
        },
    )
    .done()
}

#[cfg(test)]
mod tests {
    use super::tokens;

    /// The deltas put together give the text back, spaces and line breaks
    /// included: the HUD's assembly is tested on them.
    #[test]
    fn tokens_join_into_the_text() {
        let text = "Voici :\n\n- **un** essai,  avec\tdes espaces.";
        let pieces = tokens(text);
        assert_eq!(pieces.concat(), text);
        assert!(pieces.iter().all(|t| !t.is_empty()));
        assert_eq!(tokens(" intégration"), [" intég", "ration"]);
    }
}
