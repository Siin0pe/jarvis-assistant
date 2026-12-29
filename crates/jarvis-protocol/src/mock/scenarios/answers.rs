//! Answers streamed as the model writes them: a few characters per
//! `turn.delta`, as llama-server's tokens arrive.

use crate::attachment::AttachedFiles;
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

/// The end of a turn that wrote its first word `first_token_ms` in.
fn ended(
    status: TurnStatus,
    first_token_ms: u64,
    first_word_ms: Option<u64>,
    total_ms: u64,
) -> Event {
    Event::TurnEnded {
        status,
        latency: LatencyStats {
            first_token_ms: Some(crate::Millis::new(first_token_ms)),
            first_word_ms: first_word_ms.map(crate::Millis::new),
            total_ms: crate::Millis::new(total_ms),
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
                lang: Lang::Fr,
            },
        );
    stream(script, 900, MOCKUP_ANSWER)
        .after(1_500, ended(TurnStatus::Done, 900, Some(1_300), 4_100))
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
                attachments: None,
                text: "Détaille les erreurs du build".into(),
            },
            lang: Lang::Fr,
        },
    );
    stream(script, 900, answer)
        .after(400, ended(TurnStatus::Done, 900, Some(1_300), 5_000))
        .done()
}

/// A long spoken request and a long answer still being written: the
/// request stays above the answer, and the answer's last lines stay in
/// the window.
#[must_use]
pub fn long_request() -> Vec<EventEnvelope> {
    let request = "Bon alors écoute, j'ai relancé le build trois fois ce matin et à chaque fois \
        les tests d'intégration tombent au même endroit, sur la connexion à la base je crois, \
        mais je ne suis pas sûr que ce soit la même erreur à chaque fois, est-ce que tu peux \
        regarder les journaux des trois exécutions, me dire ce qui change entre elles, et me \
        proposer quelque chose pour que ça passe avant la réunion de cet après-midi ?";
    let answer = "J'ai lu les journaux des trois exécutions. Les deux premières échouent sur \
        test_db_connect, avec un délai dépassé après 5 secondes : la base n'était pas encore \
        prête. La troisième échoue plus loin, sur test_db_pool, à la deuxième connexion du pool, \
        avec la même erreur de délai. Dans les trois cas, la base démarre en 7 à 8 secondes sur \
        le runner, alors que les tests n'attendent que 5 secondes et ne réessaient jamais. Rien \
        d'autre ne change entre les exécutions : même commit, même image, mêmes variables. Je te \
        propose deux choses. D'abord, passer le délai de connexion des tests à 20 secondes, ce \
        qui couvre le démarrage le plus lent mesuré avec une bonne marge. Ensuite, attendre que \
        la base réponde avant de lancer la suite, avec une vérification de santé toutes les \
        secondes. Avec ces deux changements, la suite devrait passer avant ta réunion. Je peux \
        préparer la modification et relancer le build tout de suite si tu veux.";
    let script = Script::new(Some("turn-9"))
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
                    text: request.into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        );
    stream(script, 900, answer)
        .after(600, ended(TurnStatus::Done, 900, Some(1_300), 14_000))
        .done()
}

/// The user speaks while Jarvis listens: the request grows as
/// `listen.partial`, then its final replaces it.
#[must_use]
pub fn live_transcript() -> Vec<EventEnvelope> {
    let request = "Cherche les derniers résultats du build et résume-moi les erreurs.";
    let script = Script::new(Some("turn-8"))
        .after(0, shortcuts())
        .after(
            0,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .after(
            400,
            Event::ListenPartial {
                text: "Cherche les derniers".into(),
            },
        )
        .after(
            400,
            Event::ListenPartial {
                text: "Cherche les derniers résultats du build".into(),
            },
        )
        .after(
            500,
            Event::ListenPartial {
                text: "Cherche les derniers résultats du build et résume".into(),
            },
        )
        .after(
            600,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: request.into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(
            0,
            Event::ListenPartial {
                text: String::new(),
            },
        );
    stream(script, 900, "Deux tests échouent.")
        .after(400, ended(TurnStatus::Done, 900, Some(1_300), 2_000))
        .done()
}

/// A typed request whose answer the user stops with « Arrêter ».
#[must_use]
pub fn typed_stop() -> Vec<EventEnvelope> {
    let script = Script::new(Some("turn-8")).after(0, shortcuts()).after(
        3_000,
        Event::TurnStarted {
            input: UserInput::Text {
                attachments: None,
                text: "Résume la réunion de lundi".into(),
            },
            lang: Lang::Fr,
        },
    );
    stream(
        script,
        700,
        "La réunion de lundi a fixé la date du lancement au 14 et confié les tests",
    )
    .after(200, ended(TurnStatus::Interrupted, 700, None, 1_530))
    .done()
}

/// A typed request about two files the user attached, answered with the voice
/// off: the words wait for no sound.
#[must_use]
pub fn attached_files() -> Vec<EventEnvelope> {
    let paths = ["cours.pdf", "schéma.png"].map(|name| format!(r"C:\Users\me\Documents\{name}"));
    let silent = Event::VoiceOutput { enabled: false };
    let script = Script::new(Some("turn-9")).after(0, silent).after(
        3_000,
        Event::TurnStarted {
            input: UserInput::Text {
                text: "Compare le cours et le schéma".into(),
                attachments: AttachedFiles::try_from(paths.to_vec()).ok(),
            },
            lang: Lang::Fr,
        },
    );
    stream(
        script,
        700,
        "Le schéma reprend les trois étapes du cours, sauf la dernière.",
    )
    .after(600, ended(TurnStatus::Done, 700, None, 2_400))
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
