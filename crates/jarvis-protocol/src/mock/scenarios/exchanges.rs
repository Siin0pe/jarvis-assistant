//! Recent answered exchanges shown on the right of the full screen (JAR-571).

use crate::event::{Event, EventEnvelope};
use crate::history::Exchange;
use crate::ids::TurnId;
use crate::model::ModelHealth;
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::units::Millis;
use crate::voice::Lang;

use super::script::Script;

/// Three earlier answered exchanges loaded via `session.changed`, followed by
/// a fourth answered turn shown at the bottom of the full screen.
#[must_use]
pub fn recent_exchanges() -> Vec<EventEnvelope> {
    Script::new(Some("turn-4"))
        .after(
            0,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            0,
            Event::SessionChanged {
                exchanges: vec![
                    Exchange {
                        turn_id: TurnId::new("turn-1"),
                        request: Some("Quelle heure est-il ?".to_owned()),
                        answer: "Il est 9 h 30.".to_owned(),
                        lang: Lang::Fr,
                    },
                    Exchange {
                        turn_id: TurnId::new("turn-2"),
                        request: Some("Quel temps fait-il à Lyon ?".to_owned()),
                        answer: "Ciel dégagé, 14 degrés cet après-midi.".to_owned(),
                        lang: Lang::Fr,
                    },
                    Exchange {
                        turn_id: TurnId::new("turn-3"),
                        request: Some("Convertis 120 miles en kilomètres.".to_owned()),
                        answer: "120 miles font environ 193 kilomètres.".to_owned(),
                        lang: Lang::Fr,
                    },
                ],
            },
        )
        .after(
            500,
            Event::TurnStarted {
                input: UserInput::Text {
                    text: "Et pour demain ?".to_owned(),
                    attachments: None,
                },
                lang: Lang::Fr,
            },
        )
        .after(
            500,
            Event::TurnDelta {
                text: "Demain, quelques nuages le matin puis éclaircies, 15 degrés.".to_owned(),
            },
        )
        .after(
            1_000,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(Millis::new(500)),
                    first_word_ms: None,
                    total_ms: Millis::new(1_500),
                },
                error: None,
            },
        )
        .done()
}
