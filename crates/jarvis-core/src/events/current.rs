//! The state the bus's events carry whole, kept as each one is published
//! (JAR-138): a client that starts, reloads or lags reads it in `status`
//! instead of waiting for the next change. A leaf of the bus: it imports
//! only the protocol.

use std::collections::VecDeque;

use jarvis_protocol::{Event, ModelInstall, Notice, NoticeId, Theme, UpdateState, VoiceHealth};

/// Open notices kept: [`EVENTS_KEPT`](super::EVENTS_KEPT), the oldest
/// dropped past it, so that notices nobody closes never grow the memory.
const NOTICES_KEPT: usize = super::EVENTS_KEPT;

/// The last value of each state only events carry. The model's health is
/// not here: the orchestrator keeps it, to refuse a request it cannot run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Current {
    /// `voice.health`; `None` until the voice reports.
    pub(crate) voice: Option<VoiceHealth>,
    /// `theme.changed`; the default (Jarvis, dark) before any.
    pub(crate) theme: Theme,
    /// `update.state`; `None` until an update service reports (JAR-36).
    pub(crate) update: Option<UpdateState>,
    /// `notice` not yet `notice.closed`, oldest first.
    pub(crate) notices: VecDeque<Notice>,
    /// `speech.state`: Jarvis's voice plays.
    pub(crate) speaking: bool,
    /// `models.state`; `None` until the installation has read what is
    /// installed (JAR-37).
    pub(crate) models: Option<ModelInstall>,
}

impl Current {
    /// Applies `event`, published now; any other event changes nothing.
    pub(crate) fn apply(&mut self, event: &Event) {
        match event {
            Event::VoiceHealth { health } => self.voice = Some(health.clone()),
            Event::ThemeChanged { theme } => self.theme.clone_from(theme),
            Event::UpdateState { state } => self.update = Some(state.clone()),
            Event::Notice { notice } => {
                if self.notices.len() == NOTICES_KEPT {
                    self.notices.pop_front();
                }
                self.notices.push_back(notice.clone());
            }
            Event::NoticeClosed { id } => self.notices.retain(|notice| &notice.id != id),
            Event::SpeechState { speaking } => self.speaking = *speaking,
            Event::ModelsState { install } => self.models = Some(install.clone()),
            _ => {}
        }
    }

    /// Whether the notice `id` is open.
    pub(crate) fn is_open(&self, id: &NoticeId) -> bool {
        self.notices.iter().any(|notice| &notice.id == id)
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::NoticeLevel;

    use super::*;

    fn notice(id: &str) -> Notice {
        Notice {
            id: NoticeId::new(id),
            plugin_id: None,
            level: NoticeLevel::Info,
            text: id.to_owned(),
            spoken: false,
            actions: Vec::new(),
        }
    }

    #[test]
    fn the_oldest_notice_goes_past_the_limit() {
        let mut current = Current::default();
        for n in 0..=NOTICES_KEPT {
            current.apply(&Event::Notice {
                notice: notice(&n.to_string()),
            });
        }
        assert_eq!(current.notices.len(), NOTICES_KEPT);
        assert!(!current.is_open(&NoticeId::new("0")));
        assert!(current.is_open(&NoticeId::new("1")));
    }

    #[test]
    fn a_closed_notice_is_no_longer_open() {
        let mut current = Current::default();
        current.apply(&Event::Notice {
            notice: notice("a"),
        });
        current.apply(&Event::NoticeClosed {
            id: NoticeId::new("a"),
        });
        assert_eq!(current.notices, []);
    }
}
