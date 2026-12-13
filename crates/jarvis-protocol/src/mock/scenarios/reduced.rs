//! Scripted streams for the reduced window: notices that pile up by the
//! orb then close.

use crate::event::{Event, EventEnvelope};
use crate::ids::{NoticeId, PluginId};
use crate::notice::{Notice, NoticeAction, NoticeLevel};
use crate::voice::ListenState;

use super::script::Script;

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
