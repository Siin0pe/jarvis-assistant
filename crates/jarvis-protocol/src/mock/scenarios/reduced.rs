//! Scripted streams for the reduced window (JAR-148): the states its status
//! bubble names, one after the other, and notices that pile up by the orb
//! then close.

use crate::event::{Event, EventEnvelope};
use crate::ids::{NoticeId, PluginId};
use crate::model::ModelHealth;
use crate::notice::{Notice, NoticeAction, NoticeLevel};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::voice::{Lang, ListenState, VoiceHealth};

use super::script::Script;

/// The model starts, then a spoken request: listening, working on it,
/// speaking, listening for a follow-up, back to rest; the user pauses and
/// resumes; at last the model server fails for good. Each state lasts at
/// least half a second, so a GIF at 15 fps shows every one.
#[must_use]
pub fn bubble_states() -> Vec<EventEnvelope> {
    let listen = |state| Event::ListenState { state };
    let model = |health| Event::ModelHealth { health };
    Script::new(None)
        .after(
            0,
            Event::VoiceHealth {
                health: VoiceHealth::Ready,
            },
        )
        .after(0, listen(ListenState::Idle))
        .after(0, model(ModelHealth::Starting))
        .after(700, model(ModelHealth::Ready))
        .after(500, listen(ListenState::Active))
        .turn("turn-bubble")
        .after(
            500,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Jarvis, quel temps fera-t-il demain ?".into(),
                    lang: Lang::Fr,
                },
            },
        )
        .after(300, Event::TurnWorking)
        .after(
            800,
            Event::TurnDelta {
                text: "Demain, du soleil et 14 degrés.".into(),
            },
        )
        .after(5, Event::SpeechState { speaking: true })
        .after(800, Event::SpeechState { speaking: false })
        .after(
            1,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(1_150),
                    first_word_ms: Some(1_300),
                    total_ms: 1_910,
                },
                error: None,
            },
        )
        .after(600, listen(ListenState::Idle))
        .after(500, listen(ListenState::Paused))
        .after(700, listen(ListenState::Idle))
        .after(
            400,
            model(ModelHealth::Down {
                reason: "llama-server stopped 3 times in a row".into(),
            }),
        )
        .done()
}

/// Four notices arrive by the orb, from Jarvis and from plugins; past
/// three the oldest folds away. The reminders plugin closes its reminder,
/// then Jarvis closes the warning it no longer needs.
#[must_use]
pub fn notice_stack() -> Vec<EventEnvelope> {
    let notice = |id: &str, plugin: Option<&str>, level, text: &str, actions| Event::Notice {
        notice: Notice {
            id: NoticeId::new(id),
            plugin_id: plugin.map(PluginId::new),
            level,
            text: text.into(),
            spoken: false,
            actions,
        },
    };
    let reminder = vec![NoticeAction {
        label: "C'est fait".into(),
        tool: "reminders.done".into(),
        arguments: serde_json::json!({ "id": "rem-2" }),
    }];
    Script::new(None)
        .after(
            0,
            Event::ListenState {
                state: ListenState::Idle,
            },
        )
        .after(
            400,
            notice(
                "notice-r1",
                Some("jarvis.reminders"),
                NoticeLevel::Info,
                "Rappel : sortir le linge.",
                reminder,
            ),
        )
        .after(
            800,
            notice(
                "notice-u1",
                None,
                NoticeLevel::Success,
                "Une mise à jour de Jarvis est prête.",
                Vec::new(),
            ),
        )
        .after(
            800,
            notice(
                "notice-m1",
                None,
                NoticeLevel::Warning,
                "La fonction Mail a redémarré après une erreur.",
                Vec::new(),
            ),
        )
        .after(
            800,
            notice(
                "notice-a1",
                None,
                NoticeLevel::Error,
                "La fonction Agenda est coupée : elle a planté trois fois de suite.",
                Vec::new(),
            ),
        )
        .after(
            1_200,
            Event::NoticeClosed {
                id: NoticeId::new("notice-r1"),
            },
        )
        .after(
            900,
            Event::NoticeClosed {
                id: NoticeId::new("notice-m1"),
            },
        )
        .done()
}
